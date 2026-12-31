"""Cycles study renderer. The only inputs for the characters are reassembled GLBs."""
import argparse
from pathlib import Path
import sys, random, math, json
from math import sin, cos, tau, pi
import bpy

HERE = Path(__file__).resolve().parent
sys.path.insert(0,str(HERE))
import kit

def setup(config):
    global args, sc
    args = config
    if not bpy.app.background:
        raise RuntimeError("Run in background mode")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc=bpy.context.scene
    sc.render.engine="CYCLES"
    sc.cycles.samples=args.samples
    sc.cycles.max_bounces=0
    sc.cycles.use_denoising=False
    sc.view_settings.view_transform="Standard"
    sc.render.resolution_percentage=100
    sc.render.resolution_x=args.width
    sc.render.image_settings.color_mode="RGB"


if __name__ == "__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument('view',choices=["lineup","variants","snow","meadow","twilight","giants"])
    parser.add_argument('--width',type=int,default=1500)
    parser.add_argument('--samples',type=int,default=4)
    parser.add_argument('--out',type=Path,default=HERE/"proofs")
    parser.add_argument('--save',action='store_true')
    args=parser.parse_args(sys.argv[sys.argv.index('--')+1:])
    setup(args)
else:
    args = argparse.Namespace(view=None)

rng=random.Random(787)
mats={}


def rgb(code):
    return kit.paint("wash",code)["pbrMetallicRoughness"]["baseColorFactor"]


def wash(code,kind="pigment"):
    if (code,kind) in mats:
        return mats[code,kind]
    m=bpy.data.materials.new(kind+"."+code)
    mats[code,kind]=m
    m.diffuse_color=rgb(code)
    m.use_nodes=True
    tree=m.node_tree
    tree.nodes.clear()
    def new(node, x, y):
        o=tree.nodes.new("ShaderNode"+node)
        o.location=(x,y)
        return o
    def feed(f,v):
        if hasattr(v,"node"):
            tree.links.new(v,f)
        else:
            f.default_value=v
    def math_node(op,a,b,x,y):
        o=new("Math",x,y)
        o.operation=op
        feed(o.inputs[0],a)
        feed(o.inputs[1],b)
        return o.outputs[0]
    def mix(a,b,f,x,y):
        o=new("MixRGB",x,y)
        for socket,arg in zip(o.inputs,[f,a,b]):
            feed(socket,arg)
        return o.outputs[0]
    def ramp(v,pairs,x,y):
        o=new("ValToRGB",x,y)
        feed(o.inputs[0],v)
        stops=o.color_ramp.elements
        stops.remove(stops[1])
        for i,(k,c) in enumerate(pairs):
            e=stops.new(k) if i else stops[0]
            e.position=k
            e.color=rgb(c) if isinstance(c,str) else c
        return o.outputs[0]
    geo=new("NewGeometry",-1490,300)
    pos=geo.outputs["Position"]
    if kind=="pigment":
        pos=new("TexCoord",-1513,-147).outputs["Object"]
    def grain(scale,detail,y):
        tex=new("TexNoise",-1160,y)
        feed(tex.inputs["Vector"],pos)
        tex.inputs["Scale"].default_value=scale
        tex.inputs["Detail"].default_value=detail
        tex.inputs["Roughness"].default_value=.715
        return tex.outputs["Fac"]
    body=grain(2.72,4.2,150)
    paper=grain(259,2,-530)
    wet=grain(17,3,-176)
    cloud=math_node("ADD",body,wet,-920,106)
    base=rgb(code)
    def tone(a,hue,b):
        return [min(1,max(.001,k*a+j*b)) for k,j in zip(base[:3],rgb(hue))]+[1]
    if kind=="pigment":
        def dot(axis,y):
            o=new("VectorMath",-1150,y)
            o.operation="DOT_PRODUCT"
            feed(o.inputs[0],geo.outputs["Normal"])
            feed(o.inputs[1],axis)
            return o.outputs["Value"]
        light=dot((-.66,-.22,.718),576)
        front=dot(geo.outputs["Incoming"],831)
        jitter=math_node("SUBTRACT",cloud,1,-722,248)
        shaded=math_node("ADD",light,math_node("MULTIPLY",jitter,.245,-520,247),-295,480)
        f=math_node("MULTIPLY_ADD",shaded,.37,-95,475)
        f.node.inputs[2].default_value=.51
        pigment=ramp(f,[(0,tone(.42,"5e497a",.225)),(.505,tone(.44,"624073",.191)),
                   (.53,tone(.935,"ce7058",.025)),(.744,base),(.765,tone(1.08,"ffce86",.059)),
                   (1,tone(1.17,"ffcf83",.107))],104,484)
        edge=math_node("ADD",front,math_node("MULTIPLY",jitter,.146,-504,899),-183,813)
        stroke=ramp(edge,[(.06,[.74,.74,.74,1]),(.28,[0,0,0,1])],81,827)
        pigment=mix(pigment,tone(.36,"593356",.22),stroke,429,634)
        # Let the shadow carry more pigment than the sunlit paper.
        dilution=ramp(cloud,[(.49,tone(.68,"745480",.08)),(.946,tone(.94,"d89578",.03)),
                      (1.23,tone(1.14,"ffe3be",.061)),(1.51,tone(1.1,"fff0c0",.24))],39,121)
        pigment=mix(pigment,dilution,.176,627,443)
    elif kind=="sky":
        axis=new("SeparateXYZ",-765,787)
        feed(axis.inputs[0],pos)
        f=math_node("MULTIPLY",axis.outputs[2],.25,-529,716)
        f=math_node("ADD",f,math_node("MULTIPLY",cloud,.147,-764,463),-251,685)
        sky={"snow":["ffdca6","ffddbd","e8a49b","956b88","513f61"],
             "meadow":["fff0b8","ffedc0","baddca","84c1c6","579bb1"],
             "twilight":["ffd992","ffd686","ea906a","a75970","4c3a63"]}
        pigment=ramp(f,list(zip([0,.394,.641,.867,1],sky[args.view])),133,661)
    else:
        pigment=ramp(cloud,[(.48,tone(.958,"443258",.027)),(.933,tone(.982,"633a65",.01)),
                     (1.24,tone(1.019,"ffedcd",.008)),(1.56,tone(1.023,"ffeee0",.013))],116,227)
    # Dry-brush grain in scene coordinates. No specular or camera-projected paint.
    fleck=ramp(paper,[(.212,[0,0,0,1]),(.565,[.016,.016,.016,1]),(.758,[.037,.037,.037,1]),
               (.904,[.088,.088,.088,1])],464,-284)
    paint=mix(pigment,rgb("ffeac8"),fleck,892,417)
    emission=new("Emission",1100,447)
    feed(emission.inputs[0],paint)
    feed(new("OutputMaterial",1319,444).inputs["Surface"],emission.outputs[0])
    return m


def character(name,x,y,angle,palette="ford",scale=1,swap=None,local=None):
    recipe=dict(fit=name,palette=palette,swap=swap or {},local=local or {})
    file=args.out/"assembled"/(args.view+"-"+str(len(cast))+"-"+name)
    file.parent.mkdir(exist_ok=True, parents=True)
    file.with_suffix(".json").write_text(json.dumps(recipe,indent=2)+"\n")
    kit.compose(HERE/"library",recipe,file.with_suffix(".glb"))
    bpy.ops.object.select_all(action='DESELECT')
    bpy.ops.import_scene.gltf(filepath=str(file.with_suffix(".glb")))
    actors=list(bpy.context.selected_objects)
    assert len(actors)==len(kit.load(file.with_suffix(".glb"))[0]["nodes"])
    root=bpy.data.objects.new(name,None)
    sc.collection.objects.link(root)
    cast.append(root)
    root.empty_display_size=.08
    root.location=(x,y,0)
    root.rotation_euler.z=angle
    root.scale=(scale,)*3
    for ob in actors:
        ob.parent=root
        for slot in ob.material_slots:
            tag=slot.material.get("srgb") or slot.material.name.split("_")[-1].split(".")[0]
            slot.material=wash(tag)
    for mat in list(bpy.data.materials):
        if mat.users==0:
            bpy.data.materials.remove(mat)
    return root


def stage(width,z,ratio,angle=0):
    bpy.ops.object.camera_add(location=(0,-14,z+14*math.tan(angle)))
    cam=sc.camera=bpy.context.object
    cam.rotation_euler=(pi/2-angle,0,0)
    cam.data.type="ORTHO"
    cam.data.ortho_scale=width
    sc.render.resolution_y=round(args.width*ratio)


def shape(points,y,code,kind="paper"):
    verts,faces,colors=batch.setdefault(y,([],[],[]))
    faces.append(list(range(len(verts),len(verts)+len(points))))
    verts.extend((x,y,z) for x,z in points)
    colors.append((code,kind))


def ellipse(x,z,w,h,y,c,rough=0,n=36):
    pts=[]
    for j in range(n):
        a=tau*j/n
        r=1+rough*rng.uniform(-1,1)
        pts.append((x+w*cos(a)*r,z+h*sin(a)*r))
    shape(pts,y,c)


def foot(x,w):
    ellipse(x,-.024,w,.042,1.44,"d2bba9",.175)
    for j in range(17):
        ellipse(x+rng.uniform(-.91,.91)*w,rng.gauss(-.037,.039),
                rng.uniform(.014,.24)*w,.007,1.33+j*.0001,"b8b6a7" if j%3 else "d7baa3",.24,12)


def finish():
    for y,(pts,faces,dyes) in batch.items():
        m=bpy.data.meshes.new("Wash layer")
        m.from_pydata(pts,[],faces)
        keys=list(dict.fromkeys(dyes))
        for key in keys:
            m.materials.append(wash(*key))
        for f,k in zip(m.polygons,dyes):
            f.material_index=keys.index(k)
        ob=bpy.data.objects.new("Paint "+str(round(y,3)),m)
        sc.collection.objects.link(ob)
    sc.render.filepath=str(args.out.resolve()/(args.view+".png"))
    bpy.ops.object.select_all(action="DESELECT")
    if args.save:
        sc.render.filepath="//"+args.view+".png"
        bpy.ops.wm.save_as_mainfile(filepath=str(args.out.resolve()/(args.view+".blend")),compress=True)
    bpy.ops.render.render(write_still=True)


cast=[]
batch={}
if args.view in ("lineup","variants","giants"):
    shape([(-9,-3),(9,-3),(9,6),(-9,6)],6,"f5e5cd")
    if args.view=="lineup":
        stage(7.68,1.212,.431)
        for name,x,a,w in zip(["Braidman","Brokker","Wumbus","Mygr"],[-2.869,-1.427,.336,2.607],
                          [.38,-.694,.17,.475],[.53,.24,.896,.715]):
            character(name,x,0,a)
            foot(x,w)
    elif args.view=="variants":
        stage(4.78,1.14,.602)
        character("Braidman",-1.458,0,.25)
        character("Braidman",0,0,.25,"snow",swap={"cape":"Braidman.cape.wind","clasp":"clasp.star"})
        character("Braidman",1.481,0,.25,"dusk",swap={"clasp":"clasp.tassel"},
                  local={"cape":{"red":"30455c","flame":"b7835c","wine":"213849"}})
        for x in [-1.458,0,1.481]:
            foot(x,.542)
    else:
        stage(7.84,1.432,.484)
        character("Epiphant",-1.741,0,.67,scale=.86)
        character("Bikanwarda",1.859,0,-.58)
        foot(-1.63,1.311)
        foot(1.914,1.257)
    finish()


def sweep2(path,depth,color,noise=.015):
    # A broken contour, wider at the start of a brush stroke.
    a,b=[],[]
    for x,z,r in path:
        a.append((x,z+r+rng.uniform(-noise,noise)))
        b.append((x,z-r+rng.uniform(-noise,noise)))
    shape(a+b[::-1],depth,color)


def sky():
    shape([(-10,-4),(10,-4),(10,8),(-10,8)],10,"fffafa","sky")
    sunset=args.view=="twilight"
    snow=args.view=="snow"
    x,z,r= (-.33,2.319,.595) if sunset else (-.969,2.407,.544) if snow else (.478,2.427,.353)
    for i,code in enumerate((["ffd498","ffe7ae","fff4c9"] if sunset else
                         ["ffd5a5","ffe8c2","fff7dc"] if snow else ["ffefca","fff8d4","fffde4"])):
        ellipse(x,z,r*(1.1-.05*i),r*(1.1-.05*i),9.7-i*.015,code,.008,120)
    bank=(["955579","e28c82","ed9a83","ffcd94","ffb185","ffd297"] if sunset else
          ["a5829c","d996a1","eba9ae","f9c6b7","f4c7bb","ffe2bd"] if snow else
          ["badcd1","f5edca","fff9dd","ffefc4","fff8d6","fef7ce"])
    for j in range(36):
        x,z=rng.uniform(-4,4),rng.uniform(1.414,3.712)
        size=rng.uniform(.38,1.794)
        c=bank[max(0,min(5,int((3.64-z)*3)))]
        h=rng.uniform(.013,.096)
        path=[]
        for k in range(53):
            u=k/52
            path.append((x+(u-.5)*size,z+u*.122+.016*sin(u*11+j),h*sin(u*pi)**.7*(1+.33*sin(u*17+j))))
        sweep2(path,9-j*.009,c,.008)


def ridge(y,code,x0,h,width,slope,noise=.03,trees=False):
    pts=[]
    for i in range(241):
        x=i/30-4
        z=h+slope*x+.051*sin(x*4+y)+.021*sin(x*13-y)+rng.uniform(-noise,noise)
        z+=.39*math.exp(-((x-x0)/width)**2)
        pts.append((x,z))
        if trees and i%2==0:
            pine(x,z-.036,rng.uniform(.051,.187),y+.023,code)
    shape([(-4,-2),*pts,(4,-2)],y,code)


def pine(x,z,h,y,code,light=None):
    sway=rng.uniform(-.14,.12)
    def cx(t):
        return x+t*h*sway
    for sign in [-1,1]:
        path=[(cx(1),z+h)]
        ice=[]
        for i in range(1,10):
            u=i*.105
            w=u*h*.264*rng.uniform(.558,1.14)
            path.append((cx(1-u)+sign*w,z+h*(1-u)))
            path.append((cx(1-u)+sign*w*.49,z+h*(1-u+.024)))
            if light and i%2==1:
                pts=[(cx(1-u+.12)+sign*w*.34,z+h*(1-u+.127)),
                     (cx(1-u)+sign*w,z+h*(1-u-.001)),(cx(1-u)+sign*w*.57,z+h*(1-u+.026))]
                shape(pts,y-.009,light)
        shape(path+[(x,z),(x-sign*.011*h,z)],y,code)


def sparkle(x,z,r,y,color="fffbe2"):
    pts=[]
    for i in range(8):
        a=tau*i/8
        k=.18 if i%2 else 1
        pts.append((x+.68*k*r*cos(a),z+k*r*sin(a)))
    shape(pts,y,color)


def dust(n,snow=False):
    for i in range(n):
        x=rng.uniform(-3.75,3.75)
        z=rng.uniform(-.602,3.27)
        r=rng.uniform(.002,.019 if snow else .011)
        y=-3.5 if i%7==0 else 2.311
        if i%24==0:
            sparkle(x,z,r*4,y)
        else:
            ellipse(x,z,r*1.16,r,y,rng.choice(["fffddf","fcf1e2","fffde9","f9d5b8"]),.22,7)


def trail(x,z,w,h,y,swatch,phase=0):
    path=[]
    for j in range(121):
        u=j/120
        a=u*8.1+phase
        xx=x+w*u
        zz=z+u*h+.19*sin(a)-.19*sin(phase)+.051*sin(u*19)
        path.append((xx,zz,(.009+.032*sin(pi*u))*(1+.66*cos(2*a))))
    sweep2(path,y,swatch,.003)
    for j in range(85):
        dx,dz,r=rng.choice(path)
        size=rng.uniform(.001,.012)
        ellipse(dx+rng.gauss(0,.023),dz+rng.gauss(.036,.058),size,size,y-.01,"fff9db",.27,7)


def grasses(count,colors,y,low,high):
    for i in range(count):
        x=rng.uniform(-3.4,3.4)
        z=rng.uniform(low,high)
        h=rng.uniform(.042,.216)*(.55+.73*abs(x)/3)
        if y<0:
            h*=1.3
        c=rng.choice(colors)
        lean=h*rng.uniform(-.45,1.157)
        w=h*rng.uniform(.014,.109)
        shape([(x,z),(x+w,z),(x+lean*.41+w,z+h*.55),(x+lean,z+h),
               (x+lean*.36,z+h*.561)],y-(i%12)*.002,c)
        if i%13==0:
            ellipse(x+lean,z+h,h*.068,h*.14,y-.036,"fff3be",.12,7)


def snowfield():
    stage(6.14,1.304,.623)
    sky()
    ridge(8.42,"d0949e",-.417,1.522,.643,.107)
    ridge(8.11,"b88799",1.316,1.225,1.429,-.15)
    ridge(7.923,"998399",-2.92,1.124,1.274,-.094,trees=True)
    ridge(7.029,"747594",1.616,.858,.759,.194,trees=True)
    for i in range(36):
        x=rng.uniform(-3.6,3.6)
        h=rng.uniform(.33,1.107)+.25*abs(x)
        pine(x,.192,h,5.78-i*.01,"636689","b4b4c5")
    for x,h in [(-3.09,3.34),(-2.717,2.7),(-2.429,2.363),(-.091,.431),
                (2.362,2.622),(2.645,3.098),(3.107,3.439)]:
        pine(x,.055,h,4.424+x*.163,"434c70","9caec1")
    ridge(3.81,"adb2c5",1.803,.222,1.246,.008,.014)
    ridge(3.27,"d9d0cd",-2.826,.13,.883,.012,.01)
    ridge(2.681,"fff0d9",3.115,.132,.753,.036,.004)
    for i in range(38):
        x=rng.uniform(-3.38,3.38)
        z=rng.uniform(-.53,-.03)
        w=rng.uniform(.11,.743)
        sweep2([(x-w,z,0),(x,z+.03,.012),(x+w,z+.069,.0)],2.29-i*.001,
              rng.choice(["eccfca","f5dfcf","b3b5c3","ffe8d2"]),.009)
    character("Braidman",-1.395,-.09,.724,"snow",.785,
              {"cape":"Braidman.cape.wind","clasp":"clasp.star"},
              {"cape":{"red":"d56352","wine":"993849","flame":"ef9265"}})
    character("Bikanwarda",1.039,0,-.686,"snow",.896,local={
        "body":{"tide":"476683","dusk":"3a536d"},"ears":{"tide":"54748b","foam":"7fb4bc"},
        "trunk":{"tide":"486584","foam":"a1cec2"}})
    foot(-1.418,.521)
    foot(1.117,1.173)
    trail(-1.395,1.099,-2.173,1.064,.632,"e8a69f",.1)
    trail(-1.433,1.083,-2.071,1.056,.73,"aed8c8",.67)
    trail(-1.416,1.098,-1.943,1.03,.54,"fce4c3",1.31)
    trail(-3.41,-.206,6.831,.12,-2.76,"ecd4d1",.9)
    for i in range(70):
        x=rng.uniform(-1.164,-.534)
        z=1.269+(x+1.156)*.238+rng.gauss(0,.047)
        sparkle(x,z,rng.uniform(.003,.039),-2.514)
    dust(458,True)
    for x,z in [(-.847,1.337),(-1.092,1.297),(.359,2.41),(.695,2.608),(-.214,2.381)]:
        sparkle(x,z,.087,-2.933)
    grasses(290,["c1a699","b9a4af","ffeac6","d29985"],-3.182,-.67,-.358)
    finish()


if args.view=="snow":
    snowfield()


def distant(x,z,size,y,c):
    # River signal towers on the ridge repeat the travelers' knot.
    shape([(x-.122*size,z),(x+.074*size,z),(x+.044*size,z+.409*size),
           (x+.078*size,z+.504*size),(x-.087*size,z+.504*size),
           (x-.051*size,z+.405*size)],y,c)
    shape([(x-.155*size,z+.496*size),(x+.162*size,z+.496*size),(x+.036*size,z+.593*size),
           (x,z+.779*size),(x-.038*size,z+.592*size)],y,c)
    ellipse(x,z+.409*size,.022*size,.052*size,y-.014,"ffebb7")
    sweep2([(x,z+.682*size,.035*size),(x-.195*size,z+.645*size,.025*size),
           (x-.328*size,z+.674*size,.001)],y-.028,"dc886c",.002)


def meadow():
    stage(6.471,1.238,.58)
    sky()
    ridge(8.425,"d8ce9c",1.913,1.471,1.433,.124)
    ridge(8.28,"a0b9a6",-1.791,1.295,.721,-.149)
    ridge(8.031,"719d91",2.424,1.034,.73,.173,.016,True)
    ridge(7.387,"739692",-1.713,1.11,1.484,-.19,.028,True)
    ridge(6.57,"588378",1.742,.726,1.024,.08,.015,True)
    for x,z,r in [(0,1.123,.72),(.194,1.136,.508),(-.197,1.096,.364)]:
        distant(x,z,r,7.09,"588078")
    shape([(-4,-1),(4,-1),(4,.793),(-4,.793)],5.36,"8ec2b5")
    for i in range(143):
        x=rng.uniform(-3.681,3.681)
        z=rng.uniform(.237,.798)
        ellipse(x,z,rng.uniform(.039,.408),rng.uniform(.002,.018),5.14-i*.0003,
                rng.choice(["d3ddaf","ffeab7","659f99","a0ccb7"]),.34,12)
    ridge(4.812,"96aa60",-3.194,.23,1.559,-.065,.015)
    ridge(3.871,"cbd372",3.102,.112,1.273,.023,.011)
    ridge(3.574,"e7d896",3.97,.057,1.21,-.003,.015)
    grasses(1332,["788556","adb457","e2d676","a1be6c","f5de72","5b8864"],3.3,.02,.248)
    character("Wumbus",-1.101,0,.378,"ford",1.043,{"clasp":"clasp.tassel"})
    character("Brokker",1.191,.319,-.817,"ford",1.015)
    foot(-1.089,1.008)
    foot(1.198,.458)
    for side in [-1,1]:
        for j in range(76):
            x=side*rng.uniform(2.126,3.602)
            z=rng.uniform(-.264,.494)
            h=rng.uniform(.136,.513)
            c=rng.choice(["b6be57","839c48","adb660","c8cf70"])
            shape([(x,z),(x+.05,z),(x+.3*h,z+h*.677),(x+h*.72,z+h),
                  (x+.118*h,z+h*.622)],-2.2+.002*j,c)
            if j%4==0:
                ellipse(x+h*.72,z+h,.027,.042,-2.28,"fff5ce",.24,9)
    grasses(692,["e8b64b","eec977","d2bd6a","ffdf84","9ca354"],-2.09,-.701,-.108)
    grasses(351,["577964","859158","bfa95e","8a994c"],-2.53,-.718,-.392)
    dust(114)
    for j in range(29):
        x=rng.uniform(-3.2,3.233)
        z=rng.uniform(.62,2.925)
        if z<2.341 and .31<abs(x)<1.946:
            continue
        sweep2([(x,z,.001),(x+.053,z+.036,.015),(x+.087,z+.053,.002)],
               -2.384,"fff3c9" if j%3 else "ea8d56",.004)
    finish()


def evening():
    stage(6.188,1.287,.635)
    sky()
    ridge(8.022,"c17572",2.439,1.634,1.072,.121,.023)
    ridge(7.761,"9d5d6c",-2.821,1.211,1.421,-.17,.04,True)
    ridge(7.362,"794e68",2.953,.918,1.285,.108,.025,True)
    ridge(6.629,"604661",-2.64,.809,1.557,-.13,.008,True)
    for x,z,r in [(-2.458,1.697,1.062),(-2.716,1.699,.786),(-2.22,1.647,.627)]:
        distant(x,z,r,7.553,"76475f")
    shape([(-4,-2),(4,-2),(4,.752),(-4,.752)],5.23,"df8872")
    for j in range(330):
        x=rng.uniform(-3.44,3.44)
        z=rng.uniform(-1,.754)
        glow=abs(x+.43)<(.42+.37*(1-z))*rng.random()
        ellipse(x,z,rng.uniform(.037,.761),rng.uniform(.006,.042),5-j*.0009,
            rng.choice(["ffe19e","ffca83","fff1b7"]) if glow else
            rng.choice(["a95f71","df8770","ad6a7d","f4a270"]),.26,12)
    character("Mygr",1.416,-.133,.473,"dusk",1.069,{"coat_tails":"Mygr.coat_tails.wind","clasp":"clasp.star"})
    character("Epiphant",-1.328,.103,-.617,"dusk",.766,local={
        "body":{"mist":"736782","accent_396477":"564a74"},"ears":{"mist":"816581"},"trunk":{"mist":"776786"}})
    for x,w in [(-1.532,.887),(1.375,.77)]:
        for j in range(25):
            ellipse(x+rng.uniform(-w,w),rng.gauss(-.064,.064),rng.uniform(.041,.337),
                rng.uniform(.003,.023),-2.114+j*.002,"f8b077" if j%2 else "925b74",.237,13)
    for j in range(6):
        x=rng.uniform(-2.819,2.106)
        z=rng.uniform(2.211,3.116)
        for d in [-1,1]:
            sweep2([(x,z,.002),(x+d*.047,z+.043,.011),(x+d*.102,z+.049,.001)],
                    8.512,"935b6c",.003)
    trail(-3.286,-.166,6.458,.456,-2.513,"f4aa7c",1.85)
    dust(183)
    grasses(352,["463554","613955","835067"],-3.1,-.816,-.481)
    finish()


if args.view=="meadow":
    meadow()
if args.view=="twilight":
    evening()
