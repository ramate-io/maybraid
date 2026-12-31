"""Maybraid • Low water. Standalone, metres, +Z up and -Y forward."""
import argparse
import math
from math import cos, sin, pi, tau
from pathlib import Path
import sys

import bpy
from mathutils import Vector as V

def setup():
    global args, scene
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, default=Path.cwd() / "ford-renders")
    parser.add_argument("--view", default="lineup", choices=[
        "lineup", "Braidman", "Brokker", "Wumbus", "Mygr", "Epiphant", "Bikanwarda"])
    parser.add_argument("--portrait", action="store_true")
    parser.add_argument("--width", type=int, default=2200)
    parser.add_argument("--samples", type=int, default=12)
    parser.add_argument("--save", action="store_true")
    parser.add_argument("--scene-only", action="store_true", help="Write the editable scene and skip rendering")
    parser.add_argument("--movie", action="store_true")
    parser.add_argument("--frame", type=int, default=1)
    parser.add_argument("--angle", type=float, default=0.)
    args = parser.parse_args(sys.argv[sys.argv.index("--")+1:] if "--" in sys.argv else [])
    args.out.mkdir(parents=True, exist_ok=True)
    if not bpy.app.background:
        raise RuntimeError("Run this scene builder in a separate Blender background process.")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = 'CYCLES'
    scene.cycles.samples = args.samples
    scene.cycles.max_bounces = 3
    scene.cycles.use_denoising = False
    scene.render.resolution_percentage = 100
    scene.view_settings.view_transform = "Standard"
    scene.world = bpy.data.worlds.new("Mist")
    scene.world.color = (.41, .49, .61)
    scene.render.image_settings.file_format = 'PNG'


ink, hair, glint = "20192c", "302439", "fff5de"
cream, shell, gold, brass = "ffe7b6", "e4bc8d", "ffb633", "b3642d"
red, flame, wine = "ef4624", "ff702b", "8b2538"
blue, dark, lake = "324b70", "24324c", "297682"
jade, mint = "4ec8ab", "a7f3cd"
nut, clay, toast = "583333", "915139", "c8824d"
skin, blush = "b96641", "da764c"
mats, roots = {}, {}
root = None
args = None


def colour(code):
    return [((v/255+.055)/1.055)**2.4 for v in bytes.fromhex(code)] + [1]


def paint(code):
    if code in mats:
        return mats[code]
    m = mats[code] = bpy.data.materials.new(code)
    m.use_nodes = True
    m.diffuse_color = colour(code)
    tree = m.node_tree
    bs = tree.nodes.get("Principled BSDF")
    polished = code in (brass, gold, jade, mint, ink, glint)
    bs.inputs['Roughness'].default_value = .33 if polished else .84
    bs.inputs['Specular IOR Level'].default_value = .32 if polished else .16
    if code in (gold, brass):
        bs.inputs['Metallic'].default_value = .44
    # Soft wash mapped in object space so the colour follows the cut of each piece.
    noise = tree.nodes.new("ShaderNodeTexNoise")
    noise.location = (-690, 200)
    noise.inputs["Scale"].default_value = 5
    noise.inputs["Detail"].default_value = 4
    ramp = tree.nodes.new("ShaderNodeValToRGB")
    ramp.location = (-420, 200)
    a, b = ramp.color_ramp.elements
    a.position, b.position = .24, .74
    a.color = [k*v for k,v in zip((.69,.72,.81,1),colour(code))]
    b.color = [k*v for k,v in zip((1.14,1.1,1,1),colour(code))]
    tree.links.new(noise.outputs[0], ramp.inputs[0])
    tree.links.new(ramp.outputs[0], bs.inputs["Base Color"])
    if code in (mint, glint):
        bs.inputs["Emission Color"].default_value = colour(code)
        bs.inputs["Emission Strength"].default_value = .38
    return m


def actor(name, x, angle):
    global root
    root = roots[name] = bpy.data.objects.new(name, None)
    scene.collection.objects.link(root)
    root.location.x = x
    root.rotation_euler.z = angle + math.radians(args.angle if args else 0.)
    root.empty_display_size = .1


def mesh(name, points, faces, codes, smooth=True, sub=0):
    data = bpy.data.meshes.new(name)
    data.from_pydata(points, [], faces)
    ob = bpy.data.objects.new(name, data)
    scene.collection.objects.link(ob)
    ob.parent = root
    if isinstance(codes, str):
        codes = [codes]*len(faces)
    keys = list(dict.fromkeys(codes))
    for key in keys:
        data.materials.append(paint(key))
    for f, c in zip(data.polygons, codes):
        f.material_index = keys.index(c)
        f.use_smooth = smooth
    if sub:
        mod = ob.modifiers.new("Cut softness", "SUBSURF")
        mod.levels = mod.render_levels = sub
    return ob


def rings(name, loops, dyes, smooth=True, sub=1, caps=True):
    n = len(loops[0])
    faces, codes = [], []
    for j in range(len(loops)-1):
        for i in range(n):
            k, q = j*n+i, j*n+(i+1)%n
            faces.append((k,q,q+n,k+n))
            codes.append(dyes[min(j,len(dyes)-1)] if not isinstance(dyes,str) else dyes)
    if caps:
        last = n*(len(loops)-1)
        faces.extend([list(reversed(range(n))), list(range(last,last+n))])
        codes.extend([codes[0],codes[-1]])
    return mesh(name, sum(loops, []), faces, codes, smooth, sub)


def cut(name, rows, dyes, n=24, pleat=0, wave=0, sub=1, smooth=True):
    # Each ring can lean and drift independently over the previous one.
    loops = []
    for j,(x,y,z,w,d) in enumerate(rows):
        loop = []
        for i in range(n):
            a = tau*i/n
            fold = 1 + pleat*(cos(7*a+.42*j)+.4*sin(11*a))
            loop.append((x+w*sin(a)*fold, y-d*cos(a)*fold, z+wave*(sin(a)+.46*sin(3*a+.2))))
        loops.append(loop)
    return rings(name, loops, dyes, smooth, sub)


def egg(name, p, size, dye, tilt=0, roll=0, yaw=0, n=16, sub=1):
    w,d,h = size
    rows = [(0,0,h*sin(t),w*cos(t),d*cos(t)) for t in [pi*(i/10-.5) for i in range(1,10)]]
    o = cut(name, rows, dye, n=n, sub=sub)
    o.location = p
    o.rotation_euler = (roll, tilt, yaw)
    return o


def sweep(name, rows, dyes, sub=1, n=10, axis=None, smooth=True):
    pts = [V(row[:3]) for row in rows]
    loops = []
    for i,row in enumerate(rows):
        t = (pts[min(i+1,len(pts)-1)]-pts[max(0,i-1)]).normalized()
        if i == 0:
            u = V(axis or ((0,1,0) if abs(t.y)<.94 else (1,0,0)))
        v = t.cross(u).normalized()
        u = v.cross(t)
        w,d = row[3], row[-1]
        loops.append([pts[i]+w*cos(tau*k/n)*u+d*sin(tau*k/n)*v for k in range(n)])
    return rings(name,loops,dyes,smooth,sub)


def cord(name, pts, r, dye, sub=1):
    return sweep(name,[(*p,r) for p in pts],dye,sub,8)


def ring(p, size, dye=jade, tube=.23):
    x,y,z = p
    loops = []
    for i in range(33):
        a = tau*i/32
        loops.append([(x+size*(1+tube*cos(b))*sin(a), y+size*tube*sin(b),
                       z+size*(1+tube*cos(b))*cos(a)) for b in (tau*k/10 for k in range(10))])
    return rings("Fired river clay",loops,dye,sub=0,caps=False)


def eyes(x,y,z,w,h,base, pupils=ink, lean=0, brow=True):
    for s in [-1,1]:
        egg("Kohl", (x*s,y,z+.11*h), (w*1.13,.028,h*1.11), ink, -s*lean)
        egg("Eye", (x*s,y-.009,z), (w,.026,h), base, -s*lean)
        egg("Iris", (x*s+.12*w,y-.031,z+.03*h), (.50*w,.014,.93*h), pupils, -s*lean)
        egg("Pupil", (x*s+.14*w,y-.043,z+.07*h), (.3*w,.009,.68*h), ink)
        egg("Light", (x*s+.32*w,y-.052,z+.35*h), (w*.13,.004,w*.14), glint)
        if brow:
            sweep("Brush brow", [(s*(x-w),y+.002,z+h*1.74,.007),
                  (s*x,y-.004,z+h*2,.015),(s*(x+w*1.28),y+.031,z+h*1.77,.002)],ink)


def pendant(x,y,z,r):
    ring((x,y,z),r)
    ring((x,y+.003,z),r*.7,brass,tube=.16)
    cord("Knot",[(x,y+.02,z+r*1.6),(x,y-.018,z+r),(x,y+.002,z+.48*r)],.012,gold)


def surveyor():
    actor("Braidman", -2.49, .23)
    for s in [-1,1]:
        x = s*.17
        egg("Boot", (x,-.055,.084),(.112,.196,.085),dark,yaw=s*.18)
        egg("Sole", (x,-.055,.038),(.114,.19,.036),nut,yaw=s*.18)
        cut("Boot wrap",[(x,0,.061,.09,.107),(x,0,.26,.076,.084),(x,0,.31,.099,.094),
            (x,0,.337,.1,.099),(x,0,.37,.085,.084)],[dark,blue,brass,dark],wave=.015)
        cut("Linen breeches",[(x,0,.31,.079,.081),(x,0,.38,.118,.116),
            (x,0,.4,.135,.123),(x,0,.47,.205,.188),(x*.96,0,.65,.183,.185),
            (x*.69,0,.92,.149,.153)], [shell,cream,cream],pleat=.102,wave=.027,n=44)
    cut("Indigo coat",[(0,0,.718,.347,.247),(0,0,.74,.352,.25),(0,0,.78,.346,.242),
        (0,0,.975,.223,.165),(0,0,1.18,.259,.181),(0,0,1.35,.206,.135)],
        [dark,lake,blue,dark,blue],wave=.058,pleat=.025,n=40)
    cut("Wound girdle",[(0,0,.887,.268,.189),(0,0,.916,.27,.198),(0,0,.97,.255,.173)],
        [brass,wine], wave=-.039)
    for i in range(3):
        cord("Tassel",[(-.12+i*.019,-.195,.929),(-.15+i*.02,-.249,.82),
             (-.17+i*.022,-.26,.696+i*.022)],.012,red if i!=1 else gold)
    # The hand balances a measuring pole, the other rests on the sash.
    sweep("Pole sleeve",[(-.205,0,1.242,.111),(-.305,0,1.12,.126),(-.423,-.101,.971,.096),
        (-.465,-.204,1.153,.062),(-.474,-.208,1.187,.061)],[blue,dark,blue,brass])
    sweep("Akimbo",[(.21,0,1.23,.129),(.396,.02,1.075,.103),(.442,0,.96,.094),
          (.331,-.123,.919,.062),(.301,-.14,.903,.06)],[blue,blue,dark,brass])
    egg("Hand",(.282,-.14,.888),(.059,.059,.08),skin,tilt=.49)
    sweep("Sounding pole",[(-.53,-.208,i,.023 if i<1.38 else .034) for i in
           [.005,.08,.245,.388,.537,.69,.836,1.,1.2,1.348,1.386,1.413]],
          [brass,nut,cream,nut,cream,nut,cream,nut,nut,gold,brass],0)
    egg("Palm",(-.49,-.206,1.206),(.064,.048,.082),skin)
    for i in range(3):
        egg("Finger",(-.531,-.241,1.175+i*.032),(.044,.024,.021),skin)
    egg("Neck",(0,0,1.392),(.107,.1,.164),skin)
    cut("Rain cape",[(0,0,1.043,.437,.306),(0,0,1.059,.445,.309),(0,0,1.089,.434,.303),
        (0,0,1.147,.414,.282),(0,0,1.154,.409,.278),(0,0,1.32,.34,.224),
        (0,0,1.36,.234,.163),(0,0,1.396,.121,.127)],
        [wine,flame,cream,flame,red,red,wine],n=64,wave=.062,pleat=.026)
    cut("Rolled hood",[(0,0,1.295,.172,.17),(0,0,1.354,.244,.222),
        (0,.02,1.403,.213,.189),(0,0,1.428,.142,.131)], [wine,red,flame],wave=-.039)
    pendant(.005,-.275,1.233,.058)
    # Plane of the cheeks narrows to a decisive chin.
    cut("Face",[(0,-.077,1.393,.068,.076),(0,-.05,1.427,.133,.132),
        (0,-.02,1.508,.205,.18),(0,0,1.601,.217,.194),(0,.015,1.739,.191,.163),
        (0,0,1.792,.103,.098)],skin)
    eyes(.086,-.177,1.552,.055,.04,cream,"743127",.1)
    egg("Nose",(0,-.202,1.498),(.034,.033,.026),blush)
    cord("Smile",[(-.051,-.183,1.467),(-.02,-.192,1.45),(.02,-.191,1.452),(.06,-.18,1.479)],.006,ink)
    for s in [-1,1]:
        egg("Ear",(s*.203,-.009,1.519),(.046,.041,.065),skin)
        ring((s*.222,-.046,1.451),.039,gold,tube=.19)
        for i in range(3):
            egg("Freckle",(s*(.107+i*.016),-.168+i*.009,1.499+.006*(i%2)),(.005,.005,.005),shell,n=8)
    egg("Hair",(0,.064,1.637),(.236,.194,.195),hair)
    for s in [-1,1]:
        sweep("Fringe",[(s*.01,-.148,1.764,.064),(s*.125,-.164,1.72,.084),
             (s*.206,-.099,1.675,.052),(s*.189,-.107,1.55,.008)],hair)
    cut("Braid band",[(0,.06,1.727,.23,.224),(0,.06,1.747,.228,.22),
        (0,.064,1.789,.192,.174),(0,.064,1.81,.147,.134)],[gold,red,flame],wave=.03)
    for j in range(3):
        strand = []
        for k in range(61):
            u = k/60
            a = tau*(.003+.856*u)
            b = tau*(5*u+j/3)
            r = .278+.053*cos(b)
            strand.append((-.308+r*cos(a), .131+.053*sin(b),1.794+r*sin(a),.069-.024*u))
        sweep("Coiled braid",strand,[hair,ink,hair][j],n=8)
    sweep("Braid tie",[(-.21,.134,1.54,.075),(-.157,.127,1.564,.079),
          (-.122,.129,1.578,.082)], [red,gold])


def courier():
    actor("Brokker", -1.135, -.5)
    moss, willow, pine = "71934a", "b1be55", "184554"
    # Ankle folds back. One toe just finds the surface while the others curl.
    for s in [-1,1]:
        x = .146*s
        z = .045 if s == 1 else .192
        y = -.262 if s == -1 else .014
        sweep("Shank",[(x,0,.955,.061),(x,.097,.738,.045),(x,.146,.604,.049),
              (x,.163,.56,.061),(x,.149,.526,.032),(x,y,z,.032)], [brass,gold,brass,gold, gold])
        egg("Hock",(x,.147,.564),(.053,.046,.053),gold)
        egg("Foot",(x,y,z),(.064,.07,.042),gold)
        for i in [-1,0,1]:
            sweep("Toe",[(x,y,z,.028),(x+.073*i,y-.114,z+.012,.026),
                  (x+.119*i,y-.201+.041*abs(i),z-.024,.017),
                  (x+.124*i,y-.219+.041*abs(i),z-.049,.003)],[gold,gold,nut])
    egg("Breast",(0,0,1.209),(.342,.304,.511),moss,roll=-.08)
    egg("Bib",(0,-.107,1.269),(.249,.219,.463),cream)
    sweep("Long neck",[(0,-.121,1.414,.184),(0,-.206,1.603,.117),
          (0,-.079,1.889,.105),(0,-.102,2.026,.144)],cream)
    sweep("Nape",[(0,.052,1.52,.121),(0,-.069,1.667,.079),(0,.046,1.902,.091),
        (0,-.01,2.056,.129)],moss)
    for s in [-1,1]:
        egg("Folded wing",(s*.34,.014,1.22),(.191,.242,.417),pine,tilt=-.28*s)
        for tier,(z,h,c) in enumerate([(1.29,.842,pine),(1.438,.642,lake),
                                      (1.555,.417,moss),(1.584,.222,willow)]):
            for k in range(4):
                u = k/3
                x = s*(.262+u*.222-.055*tier)
                y = -.233+.09*u-.012*tier
                sweep("Primary" if tier==0 else "Covert",[
                    (x,y+.104,z-.1*u,.039,.056),
                    (x+s*.051,y-.005,z-.14*u-.072,.069,.117),
                    (x+s*.127,y,z-h*.62-.083*u,.061,.081),
                    (x+s*(.073+u*.154),y+.045,z-h-.166*u,.005,.006)],
                    c if k!=1 or tier!=2 else willow,axis=(0,1,0),n=8)
    egg("Head",(0,-.178,2.061),(.214,.281,.185),moss)
    egg("Throat",(0,-.246,1.99),(.149,.165,.108),cream)
    # Two mandibles and a black seam taper separately to the bill tip.
    sweep("Lower bill",[(0,-.331,2.013,.097,.054),(0,-.47,1.995,.09,.048),
        (0,-.68,1.966,.045,.024),(0,-.829,1.944,.006,.004)],brass,axis=(1,0,0))
    sweep("Bill seam",[(0,-.337,2.024,.128,.025),(0,-.508,2.012,.094,.021),
        (0,-.844,1.946,.005,.004)],ink,axis=(1,0,0))
    sweep("Upper bill",[(0,-.326,2.063,.127,.072),(0,-.486,2.056,.106,.049),
        (0,-.642,2.008,.059,.032),(0,-.867,1.936,.003,.002)],gold,axis=(1,0,0),n=7)
    for s in [-1,1]:
        egg("Mask",(s*.109,-.309,2.116),(.084,.081,.079),pine)
        egg("Eye",(s*.119,-.336,2.118),(.066,.06,.058),cream)
        egg("Amber",(s*.108,-.381,2.118),(.042,.028,.042),gold)
        egg("Iris",(s*.11,-.399,2.12),(.029,.023,.033),ink)
        egg("Light",(s*.125,-.418,2.135),(.01,.006,.011),glint)
        sweep("Brow",[(s*.063,-.382,2.154,.012),(s*.153,-.336,2.188,.032),
              (s*.198,-.194,2.202,.012),(s*.21,-.091,2.237,.002)],willow)
    for i in [-1,0,1]:
        sweep("Wind crest",[(.038*i,-.199,2.198,.063,.034),(.067*i,-.036,2.231,.093,.055),
              (.074*i,.17,2.251,.059,.046),(.128*i,.478-.131*abs(i),2.337-.066*abs(i),.002,.002)],
              [wine,red,flame] if i==0 else [moss, pine, lake],axis=(1,0,0))
    cord("Courier strap",[(-.18,-.116,1.642),(-.136,-.285,1.569),(.034,-.363,1.376),
         (.24,-.368,1.201)],.029,nut)
    cut("Letter pouch",[(.207,-.362,1.015,.118,.053),(.207,-.362,1.028,.149,.069),
        (.207,-.362,1.252,.137,.064),(.207,-.362,1.271,.144,.068)], [brass,clay,nut],sub=1)
    for i in range(2):
        cut("Letter",[(.2,-.36,1.231,.116,.019),(.203,-.36+i*.03,1.33+i*.027,.104,.014)],
            cream if i else shell,n=6,sub=0,wave=.041*(-1)**i)
    pendant(.203,-.438,1.179,.04)


def potter():
    actor("Wumbus", .468, .12)
    bark, honey, rust = "482837", "f79719", "78362a"
    egg("Mantle",(0,.15,1.183),(.802,.557,.907),nut)
    for s in [-1,1]:
        egg("Haunch",(s*.386,.051,.405),(.349,.369,.398),nut)
        egg("Foot",(s*.396,-.084,.164),(.3,.361,.165),bark)
        for j in range(4):
            egg("Toe",(s*(.208+.121*j),-.351,.101),(.093,.148,.099),nut)
            egg("Nail",(s*(.208+.121*j),-.466,.083),(.036,.054,.05),bark)
    egg("Body",(0,-.018,1.066),(.699,.557,.769),nut)
    cut("Potter's quilt",[(0,0,.401,.771,.584),(0,0,.423,.791,.595),
        (0,0,.45,.802,.606),(0,0,.56,.788,.61),(0,0,.659,.746,.602),
        (0,0,.82,.705,.586),(0,0,1.068,.746,.61),(0,0,1.362,.696,.556),
        (0,0,1.493,.516,.442)], [rust,gold,honey,honey,honey,gold,honey,gold],
        n=64,pleat=.031,wave=.024)
    for i in [-1,1]:
        cord("Cinch",[(.737*sin(t),-.613*cos(t),.786+i*.026+.017*sin(3*t))
            for t in [tau*k/48 for k in range(49)]],.023,red if i==-1 else wine)
        cord("Apron strap",[(i*.435,-.477,1.193),(i*.508,-.425,1.536),
             (i*.489,-.239,1.799),(i*.528,.104,1.826),(i*.552,.335,1.652)],.069,honey)
    # Separate diamond stitches ride across the bell of the apron.
    for i in range(-4,5):
        def front(a,z):
            return ((.96-.34*z)*sin(a),-(.647-.038*z)*cos(a),z+.018*sin(a))
        for k in [-1,1]:
            cord("Quilting",[front(.288*i+.144*k*j,.747-.123*j) for j in range(3)],.007,gold,0)
    for i in [-3,-2,-1,1,2,3]:
        a = i*.348
        p = V((.797*sin(a),-.625*cos(a),.59+.018*sin(a)))
        tangent = V((cos(a),sin(a),0))
        egg("Minnow",p,(.071,.02,.032),cream,yaw=a,sub=1)
        sweep("Tail",[(*list(p-tangent*.055),.01,.01),(*list(p-tangent*.1),.012,.039)],
              cream,sub=0,n=6)
        egg("Dot", p+tangent*.034+V((.018*sin(a),-.019*cos(a),0)),(.009,)*3,nut)
    pendant(.066,-.659,.691,.068)
    # A fall of guard hairs frames the muzzle and joins the high back.
    for s in [-1,1]:
        for i in range(4):
            sweep("Ruff",[(s*.266,-.214,1.925-i*.092,.149),(s*.431,-.309,1.914-i*.117,.149),
                  (s*(.538+.058*i),-.24,1.839-i*.143,.004)],nut if i%2 else rust)
        egg("Ear",(s*.35,-.22,2.013),(.16,.089,.162),nut)
        egg("Ear velvet",(s*.354,-.285,2.015),(.109,.041,.112),toast)
        egg("Inner ear",(s*.359,-.314,2.008),(.07,.021,.075),bark)
    egg("Head",(0,-.347,1.773),(.461,.349,.379),nut,n=24)
    for s in [-1,1]:
        egg("Mask",(s*.201,-.628,1.827),(.17,.067,.109),bark,tilt=.18*s)
        sweep("Worried brow",[(s*.096,-.691,1.929,.016),
              (s*.169,-.704,1.922,.029),(s*.314,-.659,1.862,.007)],toast)
    eyes(.189,-.682,1.825,.056,.052,cream,"5b3930",-.15,False)
    egg("Muzzle",(0,-.65,1.646),(.24,.174,.164),clay)
    egg("Chin",(0,-.739,1.58),(.167,.093,.094),toast)
    cut("Nose",[(0,-.825,1.621,.046,.02),(0,-.826,1.674,.136,.061),
         (0,-.816,1.731,.156,.074),(0,-.805,1.742,.126,.052)],ink)
    cord("Mouth",[(0,-.862,1.662),(0,-.839,1.599),(0,-.831,1.584)],.009,ink)
    for s in [-1,1]:
        cord("Lip",[(0,-.832,1.585),(.053*s,-.833,1.574),(.093*s,-.812,1.6)],.008,bark)
        sweep("Heavy arm",[(s*.534,-.081,1.535,.239),(s*.73,-.213,1.315,.285),
             (s*.775,-.31,1.079,.279),(s*.663,-.545,1.029,.25),
             (s*.358,-.686,1.129,.191),(s*.222,-.744,1.183,.154)],nut)
        for j in range(3):
            sweep("Elbow fur",[(s*(.639-.074*j),-.433,1.253-.107*j,.148),
                (s*(.81-.088*j),-.531,1.218-.113*j,.142),
                (s*(.936-.104*j),-.542,1.07-.109*j,.007)], nut if j!=1 else rust)
        egg("Paw",(s*.218,-.752,1.173),(.213,.166,.171),bark,tilt=-s*.288)
        for j in range(3):
            egg("Finger",(s*(.118+.015*j),-.867,1.093+j*.067),(.123,.074,.055),nut,tilt=-s*.16)
        egg("Thumb",(s*.159,-.804,1.263),(.082,.094,.075),nut)
    cut("Tea bowl",[(0,-.847,1.185,.081,.08),(0,-.847,1.215,.092,.087),
          (0,-.847,1.3,.138,.13),(0,-.847,1.346,.151,.144),
          (0,-.847,1.362,.15,.143),(0,-.847,1.365,.13,.125),
          (0,-.847,1.347,.127,.123),(0,-.847,1.338,.126,.122)],
          [brass,lake,jade,mint,cream,lake,nut],n=32)


def guard():
    actor("Mygr", 2.455, .34)
    orange, saffron, pepper, plum = "e9812b", "ffa136", "522536", "552746"
    # A single taper with painted bands. Tail rises clear of the coat.
    tail = [(-.12,.16,.781,.068),(-.408,.347,.815,.077),(-.579,.427,.952,.082),
        (-.696,.392,1.181,.081),(-.707,.327,1.324,.078),(-.691,.315,1.448,.079),
        (-.667,.291,1.546,.079),(-.636,.261,1.63,.083),(-.603,.219,1.70,.084),
        (-.524,.18,1.747,.085),(-.429,.145,1.765,.092),(-.337,.12,1.757,.084),
        (-.25,.114,1.708,.057),(-.219,.112,1.678,.007)]
    sweep("Signal tail",tail,[orange,orange,orange,pepper,saffron,pepper,saffron,pepper,
          saffron,pepper,ink,ink,ink])
    for s in [-1,1]:
        x = s*.418
        y = -s*.161
        knee = (x*.84,y-.213,.565)
        heel = (x-.129,y+.098,.292)
        sweep("Springing thigh",[(s*.118,0,.83,.173),(x*.68,y-.113,.699,.189),
             (*knee,.142)],orange)
        sweep("Lower leg",[(*knee,.141),(x*.85,y-.154,.468,.121),
              (x-.089,y+.094,.324,.084),(*heel,.079),
              (x-.04,y,.114,.071),(x,y-.04,.092,.092)],
              [orange,orange,pepper,saffron,cream])
        egg("Heel",heel,(.079,.085,.081),orange)
        egg("Paw",(x,y-.082,.089),(.133,.185,.09),cream,yaw=.28)
        for k in [-1,0,1]:
            egg("Toe",(x+.081*k+.035,y-.203+.023*abs(k),.061),(.058,.099,.06),shell)
        cut("Split shorts",[(s*.266,y-.106,.59,.179,.177),
             (s*.257,y-.108,.62,.188,.179),(s*.18,y*.34,.75,.211,.199),
             (s*.134,0,.88,.17,.188)], [red,plum,dark],wave=s*.068)
        sweep("Split tailcoat",[(s*.177,0,.908,.157,.162),(s*.254,.128,.732,.156,.188),
            (s*.28-.205,.337,.539,.131,.136),(s*.247-.337,.44,.403,.018,.018)],
            [wine,plum,red])
    cut("Crossed coat",[(0,0,.723,.316,.244),(0,0,.789,.333,.231),
        (.043,-.02,.89,.225,.197),(.122,-.061,1.094,.297,.205),
        (.129,-.069,1.251,.287,.195),(.166,-.076,1.31,.155,.162)],
        [plum,wine,plum,wine,red],wave=.069)
    cut("Girdle",[(.027,-.019,.808,.311,.252),(.035,-.024,.826,.315,.248),
        (.049,-.032,.9,.275,.241),(.051,-.036,.919,.271,.222)],
        [brass,dark,gold],wave=.062)
    pendant(-.154,-.216,.766,.054)
    sweep("Standing collar",[(-.231,.064,1.391,.026),(-.172,-.051,1.334,.134),
          (.012,-.227,1.211,.115),(.226,-.279,1.103,.022)], [red,wine,red])
    sweep("Collar",[(.42,.049,1.348,.088),(.347,-.216,1.24,.111),
        (.139,-.312,1.107,.08),(.014,-.275,1.016,.013)],wine)
    # Sling the weapon low, with the forward hand under the energy chamber.
    sweep("Near sleeve",[(-.104,-.063,1.245,.128),(-.231,-.166,1.13,.148),
         (-.26,-.241,1.044,.131),(-.256,-.262,1.028,.124)], [plum,wine,red])
    sweep("Near arm",[(-.25,-.242,1.062,.109),(-.278,-.288,.962,.074),
        (-.132,-.412,.982,.078),(-.081,-.444,.969,.073),(-.046,-.463,.961,.071),
        (-.004,-.482,.959,.057),(.046,-.495,.956,.061)],
        [orange,cream,shell,cream,shell,orange])
    sweep("Far arm",[(.31,0,1.196,.133),(.523,-.051,.908,.125),
         (.578,-.201,.747,.092),(.534,-.453,.752,.074),(.524,-.511,.811,.071)],
        [plum,wine,cream,orange])
    sweep("Grip",[(.039,-.481,.783,.056,.047),(.051,-.482,.86,.059,.049),
           (.112,-.481,1.056,.064,.053)],[brass,dark],sub=0,n=8)
    def barrel(name, runs, dyes):
        sweep(name,[(x,-.488,1.067-.298*x,r,r*h) for x,r,h in runs],dyes,sub=0,n=8)
    barrel("Receiver",[(-.054,.052,1.1),(.01,.083,1.4),(.251,.087,1.55),(.309,.076,1.23),
        (.347,.061,1.24)],[brass,blue,dark,brass])
    barrel("Tube",[(.338,.068,1),(.38,.071,1),(.537,.065,1),(.573,.069,1),(.643,.047,1),
                   (.759,.046,1),(.769,.054,1),(.804,.054,1)],
           [dark,lake,brass,dark,ink,jade,dark])
    ring((.206,-.571,1.01),.057,brass)
    egg("Cell",(.206,-.578,1.01),(.043,.015,.043),mint)
    egg("Far palm",(.514,-.486,.842),(.106,.099,.073),orange)
    egg("Fist",(.042,-.526,.938),(.088,.087,.073),orange)
    for i in range(3):
        egg("Finger",(.463+i*.04,-.55,.888-i*.012),(.027,.036,.061),saffron,tilt=.19)
        egg("Finger",(.073,-.587,.904+.029*i),(.061,.024,.019),saffron)
    egg("Neck",(.177,-.146,1.307),(.144,.148,.168),orange)
    cut("Head",[(.181,-.206,1.275,.079,.082),(.181,-.148,1.324,.154,.141),
         (.181,-.116,1.447,.254,.221),(.181,-.079,1.563,.235,.216),
         (.181,-.071,1.666,.137,.126)],orange)
    for s in [-1,1]:
        def x(d):
            return .181+s*d
        sweep("Tufted ear",[(x(.132),-.09,1.536,.098,.125),
              (x(.191),-.069,1.674,.072,.089),(x(.243),-.022,1.803,.025,.023),
              (x(.269),.015,1.914,.001,.001)],[orange,pepper,ink],axis=(0,1,0),sub=1,n=7)
        sweep("Ear velvet",[(x(.148),-.178,1.576,.029,.062),
              (x(.216),-.093,1.736,.003,.003)],"ef9970",axis=(0,1,0),n=6,sub=0)
        for j in range(3):
            sweep("Whisker plume",[(x(.126),-.21,1.476-j*.043,.083,.072),
                 (x(.207),-.219,1.448-j*.035,.061,.058),
                 (x(.352-.025*j),-.119,1.467-j*.079,.004,.005)],
                 [saffron,pepper,cream][j],axis=(0,1,0),n=7)
        sweep("Stripe",[(x(.048),-.274,1.558,.009),(x(.103),-.234,1.601,.026),
             (x(.134),-.179,1.642,.003)],pepper)
        egg("Kohl",(x(.104),-.307,1.482),(.087,.024,.043),pepper,tilt=-s*.28)
        egg("Jade eye",(x(.103),-.318,1.477),(.07,.023,.033),mint,tilt=-s*.25)
        egg("Pupil",(x(.103)+.012,-.338,1.477),(.014,.01,.032),ink)
        egg("Glint",(x(.103)+.022,-.349,1.487),(.008,.004,.008),glint)
        egg("Muzzle",(x(.044),-.308,1.389),(.073,.067,.049),cream)
        sweep("Brow",[(x(.025),-.337,1.507,.012),(x(.132),-.312,1.546,.028),
             (x(.221),-.239,1.58,.004)],pepper)
    egg("Chin",(.181,-.289,1.339),(.072,.052,.043),cream)
    cut("Nose",[(.181,-.379,1.378,.012,.012),(.181,-.369,1.417,.047,.026),
        (.181,-.358,1.429,.048,.021)],ink,n=8)


def pivot(parent, name, point, pieces, keys):
    joint = bpy.data.objects.new(name, None)
    scene.collection.objects.link(joint)
    joint.empty_display_size = .046
    joint.parent = parent
    joint.location = V(point)
    for ob in pieces:
        ob.parent = joint
        ob.location -= V(point)
    for frame, pitch, roll, yaw in keys:
        joint.rotation_euler = tuple(map(math.radians, (pitch,roll,yaw)))
        joint.keyframe_insert("rotation_euler", frame=frame)
    return joint


def listen():
    # Artist-facing pivots only. Each key is frame, pitch, roll, yaw in degrees.
    scene.render.fps = 24
    scene.frame_start, scene.frame_end = 1, 84
    def selection(actor, names):
        return [o for o in actor.children if o.name.split(".")[0] in names.split("|")]

    for name, anchor, features, start, speed, yaw, lift, tilt in [
        ("Mygr",(.181,-.116,1.36),
         "Head|Tufted ear|Ear velvet|Whisker plume|Stripe|Kohl|Jade eye|Pupil|Glint|Muzzle|Brow|Chin|Nose",
         7,6,36,11,7),
        ("Brokker",(0,-.106,1.962),
         "Head|Throat|Lower bill|Bill seam|Upper bill|Mask|Eye|Amber|Iris|Light|Brow|Wind crest",
         14,10,63,9,-8),
        ("Braidman",(0,0,1.424),
         "Face|Kohl|Eye|Iris|Pupil|Light|Brush brow|Nose|Smile|Ear|Fired river clay|Freckle|Hair|Fringe|Braid band|Coiled braid|Braid tie",
         20,9,33,14,-6),
        ("Wumbus",(0,-.286,1.687),
         "Ear|Ear velvet|Inner ear|Head|Mask|Worried brow|Kohl|Eye|Iris|Pupil|Light|Muzzle|Chin|Nose|Mouth|Lip",
         26,15,23,9,-3)]:
        body = roots[name]
        pieces = selection(body, features)
        if name == "Braidman":
            # Keep the ceramic cape clasp on the garment, below the earrings.
            pieces = [o for o in pieces if o.name.split(".")[0] != "Fired river clay"
                      or o.data.vertices[0].co.z > 1.4]
        arrive = start + speed
        for ob in pieces:
            if ob.name.split(".")[0] in ["Kohl","Eye","Iris","Light","Pupil","Glint","Jade eye","Amber"]:
                again = 54 + start // 2
                for f, height in [(start-1,1),(start+1,.075),(start+3,1),(again,1),(again+2,.085),(again+4,1)]:
                    ob.scale.z = height
                    ob.keyframe_insert("scale", frame=f)
        head = pivot(body,"Listen",anchor,pieces,
          [(1,0,0,0),(start,2,0,-2),(arrive,-lift,tilt,1.06*yaw),
           (arrive+5,-lift*.68,.64*tilt,.97*yaw),(54,-lift*.8,tilt*.86,yaw),
           (60,-lift*.87,tilt*.4,yaw),(75,2,-1,-2),(82,0,0,0),(85,0,0,0)])
        if name == "Braidman":
            pivot(head,"Follow through", V((0,.13,1.803))-V(anchor),
                  selection(head,"Coiled braid|Braid tie"),
                  [(1,0,0,0),(20,0,0,0),(29,1,-6,-19),(36,0,4,8),(44,0,0,0),
                   (59,0,0,0),(72,1,5,13),(79,0,-2,-3),(85,0,0,0)])
        if name == "Mygr":
            for s in [-1,1]:
                ear = [o for o in selection(head,"Tufted ear|Ear velvet")
                       if (o.data.vertices[0].co.x-.181)*s>0]
                pivot(head,"Prick", V((.181+s*.136,-.111,1.559))-V(anchor),ear,
                      [(1,0,0,0),(4,0,0,0),(7,0,17*s,0),(12,0,-12*s,0),
                       (18,0,0,0),(45,0,0,0),(49,0,9*s,0),(53,0,0,0)])
            pivot(body,"Counterbalance",(-.12,.16,.781),selection(body,"Signal tail"),
                  [(1,0,0,0),(9,0,0,0),(22,-9,10,2),(42,4,5,0),(67,-4,11,-2),(85,0,0,0)])
        if name == "Brokker":
            for s in [-1,1]:
                wing = [o for o in selection(body,"Primary|Covert|Folded wing")
                        if (o.location.x or o.data.vertices[0].co.x)*s>0]
                pivot(body,"Catch",(.26*s,0,1.508),wing,[(1,0,0,0),(15,0,0,0),
                      (23,-5,-6*s,0),(32,0,-1*s,0),(46,0,0,0),(85,0,0,0)])
        if name == "Wumbus":
            # A small level lift, in contrast to the tilting head above it.
            for ob in selection(body,"Paw|Finger|Thumb|Tea bowl|Heavy arm|Elbow fur"):
                home = ob.location.z
                for f,h in [(1,0),(26,0),(36,.032),(44,.019),(56,.024),(82,0)]:
                    ob.location.z = home+h
                    ob.keyframe_insert("location",frame=f)
    scene.frame_set(1)


def arrange(scene):
    # Keep each silhouette selectable on its own in the Outliner.
    for top in list(scene.collection.objects):
        if top.type != "EMPTY" or top.parent:
            continue
        collection = bpy.data.collections.new(top.name)
        scene.collection.children.link(collection)
        for ob in [top, *top.children_recursive]:
            collection.objects.link(ob)
            scene.collection.objects.unlink(ob)
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type != "VIEW_3D":
                continue
            view = area.spaces.active
            view.region_3d.view_perspective = "CAMERA"
            view.region_3d.view_camera_zoom = 10
            view.overlay.show_overlays = False
            view.shading.color_type = "MATERIAL"
            view.shading.show_cavity = True
            view.shading.cavity_type = "WORLD"
            view.shading.show_specular_highlight = False


def render():
    global root
    root = None
    bpy.ops.mesh.primitive_plane_add(size=200)
    bpy.context.object.data.materials.append(paint("b2bbac"))
    large = args.view in ('Epiphant','Bikanwarda')
    full = args.view == 'lineup' or large
    for name, obj in roots.items():
        if not full and name != args.view:
            for child in obj.children_recursive:
                child.hide_render = True
    scene.render.resolution_x = args.width
    scene.render.resolution_y = int(args.width*(.44 if full else 1.13))
    x = 0 if full else roots[args.view].location.x
    camera_at = V((x,0,1.105))
    if large:
        camera_at.z = 1.49 if args.view == "Bikanwarda" else 1.162
        scene.render.resolution_y = int(args.width*.626)
    bpy.ops.object.camera_add(location=(x,-15,3.21))
    cam = scene.camera = bpy.context.object
    cam.rotation_euler = (camera_at-cam.location).to_track_quat("-Z","Y").to_euler()
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = 7.21 if full else 2.64
    if args.portrait and not full:
        dx, dy, height, width = {
            "Braidman": (-.106, -.05, 1.482, 1.5),
            "Brokker": (-.084, -.235, 1.789, 1.32),
            "Wumbus": (0., -.48, 1.451, 2.03),
            "Mygr": (.162, -.2, 1.301, 1.45),
        }[args.view]
        cam.location = (x+dx, -15, height+1.1)
        cam.rotation_euler = (V((x+dx,dy,height))-cam.location).to_track_quat("-Z","Y").to_euler()
        cam.data.ortho_scale = width
    if large:
        cam.data.ortho_scale = 5.85 if args.view == "Bikanwarda" else 5.39
    for loc,energy,size,hue in [((-3,-4,6),505,3,(1,.84,.65)),
                                ((1,3,4),585,3,(1,.91,.66)),
                                ((4,-3,3.5),204,4,(.66,.8,1))]:
        bpy.ops.object.light_add(type="AREA", location=loc)
        ob = bpy.context.object
        ob.data.energy, ob.data.size, ob.data.color = energy, size, hue
        ob.rotation_euler = (V((0,0,1))-ob.location).to_track_quat("-Z","Y").to_euler()
    scene.render.filepath = "//"+args.view+".png"
    if args.save or args.scene_only:
        arrange(scene)
        filename = "Low-water" if args.view == "lineup" else args.view
        bpy.ops.object.select_all(action="DESELECT")
        bpy.ops.wm.save_as_mainfile(filepath=str(args.out / (filename + ".blend")), compress=True)
    if args.scene_only:
        return
    if args.movie:
        scene.render.filepath = str(args.out.resolve()/"take-")
        scene.render.use_persistent_data = True
        bpy.ops.render.render(animation=True)
    else:
        scene.render.filepath = str(args.out.resolve()/(args.view+".png"))
        scene.frame_set(args.frame)
        bpy.ops.render.render(write_still=True)




def epiphant(elder):
    # The same volute grows from the ear of a calf and the crest of an elder.
    actor("Bikanwarda" if elder else "Epiphant", .85 if elder else 1., -.53 if elder else -.68)
    slate, inset, edge, foot = (("29455d","196570","61948a","162c4b") if elder else
                              ("68959c","cb7762","edad85","396477"))
    stripe = mint if elder else cream
    egg("Back",(0,.37,1.255),(.914,1.282,.916),slate,n=28)
    egg("Belly",(0,.191,1.025),(.812,1.077,.612),foot,n=24)
    for s in [-1,1]:
        for front in [True,False]:
            x = s*(.531 if front else .558)
            y = (-.454 if front else 1.074)+s*.136
            cut("River boot",[(x,y,.011,.325,.351),(x,y,.06,.349,.368),
             (x,y,.216,.341,.33),(x,y,.291,.312,.316),(x,y,.319,.31,.31),
             (x,y,.366,.309,.311),(x,y,.398,.307,.311),(x,y,.638,.298,.316),
             (x*.95,y,1.216,.401,.446),(x*.92,y,1.435,.301,.31)],
             [foot,foot,slate,edge,slate,edge,slate,slate,slate],wave=.018,n=28)
            for i in [-1,0,1]:
                egg("Moon nail",(x+i*.167,y-.292+.041*abs(i),.096),
                    (.096,.099,.098),edge,sub=1)
    sweep("Tuft",[(0,1.468,1.526,.056),(.27,1.825,1.011,.059),(.421,1.816,.592,.048),
                  (.482,1.794,.451,.144),(.539,1.716,.346,.006)], [slate,slate,foot,foot])
    egg("Head",(0,-.76,1.613),(.821,.756,.756),slate,n=32)
    for s in [-1,1]:
        # Folded shell with a lip that rolls back into the inner ear.
        egg("Fan",(s*.899,-.533,1.886),(.629,.293,.671),foot,tilt=s*.5,n=24)
        egg("Lining",(s*.968,-.725,1.846),(.504,.169,.536),inset,tilt=s*.5,n=24)
        rim = []
        for j in range(41):
            u = j/40
            a = 3.35-9.86*u
            radius = .68-.55*u**2
            rim.append((s*(.987+radius*cos(a)),-.752-.391*u,1.891+radius*sin(a),
                       .142-.069*u if j<39 else .073-(j-39)*.053))
        sweep("Volute",rim,[slate]*17+[edge]*14+[stripe]*9,n=12)
        for j in [-1,0,1]:
            sweep("Temple markings",[(s*(.461+j*.049),-1.301,1.457+abs(j)*.056,.021),
                (s*(.545+j*.064),-1.226,1.29+abs(j)*.092,.003)], edge)
        egg("Eye socket",(s*.398,-1.368,1.691),(.197,.077,.176),foot,tilt=s*.1)
        egg("Eye",(s*.394,-1.423,1.692),(.137,.061,.129),stripe)
        egg("Iris",(s*.359,-1.47,1.693),(.094,.038,.119),jade if elder else lake)
        egg("Pupil",(s*.353,-1.495,1.697),(.056,.027,.085),ink)
        egg("Glint",(s*.357+.022,-1.518,1.749),(.027,.015,.026),glint)
        sweep("Brow",[(s*.186,-1.44,1.838,.022),(s*.332,-1.403,1.929,.072),
             (s*.494,-1.305,1.93,.069),(s*.651,-1.189,1.809,.01)],slate)
        sweep("Tusk",[(s*.413,-1.294,1.313,.124),(s*.49,-1.478,1.18,.096),
             (s*.58,-1.711,1.14,.076),(s*.616,-1.799,1.316,.006)],cream)
        if elder:
            sweep("Watershed",[(.094*s,-1.416,1.993,.031),(.268*s,-1.318,2.173,.086),
                  (.651*s,-1.148,2.393,.106),(.964*s,-1.086,2.633,.093),
                  (1.14*s,-1.007,2.85,.062),(1.292*s,-.916,3.117,.005)],
                  [brass,gold,gold,cream,cream],n=7,sub=0)
            for j in range(2):
                sweep("Branch",[(s*(.28+.38*j),-1.302+.182*j,2.183+.217*j,.066),
                     (s*(.424+.293*j),-1.228+.142*j,2.554+.145*j,.054),
                     (s*(.483+.243*j),-1.171+.153*j,2.836+.19*j,.006)],
                     [gold,cream],n=6,sub=0)
            cord("Stream",[(s*.014,-1.511,1.853),(s*.137,-1.484,1.943),
                    (s*.29,-1.39,2.016),(s*.334,-1.306,2.162)],.017,mint)
            cord("Rill",[(s*.16,-1.473,1.971),(s*.142,-1.419,2.078),
                    (s*.166,-1.32,2.194)],.012,mint)
            # Small brass cuffs follow the leg and leave the waterlines exposed.
            for j in range(2):
                y = -.454+s*.136
                cut("Bell cuff",[(s*.531,y,.491+j*.104,.326,.326),
                    (s*.531,y,.521+j*.104,.331,.331),(s*.531,y,.545+j*.104,.332,.332)],
                    [brass,gold],wave=.018,sub=0,n=32)
            for j in range(5):
                a = .58+j*.38
                egg("Dapple",(s*(.973+.594*cos(a)),-.912,1.874+.598*sin(a)),
                     (.033,.029,.033),mint,n=8)
            cord("Braid",[(s*.87,-.87,1.531),(s*1.074,-.905,1.342),
                    (s*1.028,-.944,1.113)],.021,gold)
            pendant(s*1.028,-.944,1.104,.101)
    if elder:
        sweep("Spring",[(0,-1.441,1.883,.007),(0,-1.481,2.059,.142),
              (0,-1.357,2.227,.094),(0,-1.281,2.474,.009)],[lake,jade,mint],n=5,sub=0)
    sweep("Trunk",[(0,-1.314,1.728,.226),(0,-1.494,1.544,.259),(0,-1.636,1.349,.225),
        (0,-1.676,1.187,.205),(0,-1.721,1.105,.198),(-.024,-1.811,.941,.165),
        (-.057,-1.901,.925,.158),(-.127,-2.031,.915,.139),(-.219,-2.182,1.016,.121),
        (-.327,-2.213,1.161,.11),(-.389,-2.255,1.194,.114),(-.458,-2.31,1.237,.124),
        (-.476,-2.334,1.238,.129)], [slate,slate,inset,edge,inset,edge,inset,inset,edge,
          inset,edge,inset],n=16)
    for s in [-1,1]:
        egg("Nostril",(-.48+.039*s,-2.332-.041*s,1.244),(.036,.043,.047),foot)



if __name__ == "__main__":
    setup()
    surveyor()
    if args.view in ("Epiphant","Bikanwarda"):
        elder = args.view == "Bikanwarda"
        traveler = roots["Braidman"]
        traveler.location = (-1.891 if elder else -1.748, -.729, 0)
        traveler.rotation_euler.z = .86
        if elder:
            traveler.scale = (.31,)*3
        epiphant(elder)
    else:
        courier()
        potter()
        guard()
        listen()
    render()
