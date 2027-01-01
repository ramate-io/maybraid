"""Build the modular variants. Executed in Blender background mode."""
import sys
from pathlib import Path
import json
from collections import defaultdict
from math import sin, cos, tau
import numpy as np
import bpy

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import study as s
import kit

LIB = HERE/"library"
swatches = {
    "ink": "392b40", "hair": "443347", "glint": "fffcdd",
    "cream": "ffebc7", "shell": "edc7a6", "gold": "eab04e", "brass": "b86847",
    "red": "ce4431", "flame": "ef6d3b", "wine": "873547", "blue": "434467",
    "dark": "343451", "lake": "347787", "jade": "62af9d", "mint": "bde6c9",
    "nut": "643736", "clay": "9e5442", "toast": "d99560", "skin": "c8754c", "blush": "bd5239",
}
tokens = {getattr(s,key):key for key in swatches}
for name, source, value in [
    ("reed","71934a","828444"), ("larch","b1be55","b69744"), ("pine","184554","254457"),
    ("bark","482837","48283a"), ("honey","f79719","e39232"), ("rust","78362a","8c4634"),
    ("copper","e9812b","de753b"), ("saffron","ffa136","ee9940"), ("pepper","522536","522840"),
    ("plum","552746","682b46"), ("mist","68959c","77a7a9"), ("tide","29455d","384463"),
    ("foam","61948a","79b2a0"), ("dusk","162c4b","263353")]:
    tokens[source] = name
    swatches[name] = value

# Shared fit origin at the ground under each character. Small ornaments use a unit socket.
sockets = {"Braidman":(.005,-.287,1.233,.058), "Brokker":(.203,-.45,1.179,.04),
           "Wumbus":(.066,-.67,.691,.068), "Mygr":(-.154,-.244,.766,.054)}
catalog = dict(fits={}, parts={})
sweep, cut = s.sweep, s.cut


def detail(name):
    if name == "Braidman":
        for sign in [-1,1]:
            for k in range(3):
                sweep("Flyaway",[(sign*.135,-.13,1.722,.021), (sign*.228,-.133,1.704-.032*k,.017),
                       (sign*(.251+k*.022),-.092,1.644-.036*k,.003)],s.hair)
        for side in [-1,1]:
            sweep("Temple lock",[(side*.084,-.131,1.741,.02),(side*.028,-.211,1.696,.025),
               (side*.047,-.233,1.627,.016),(side*.089,-.235,1.611,.003)],s.hair)
        # One dyed thread follows the braid all the way around.
        path=[]
        for k in range(80):
            u=k/79
            a=tau*(.003+.856*u)
            b=tau*(4.5*u)
            r=.278+.106*cos(b)
            path.append((-.308+r*cos(a),.131+.111*sin(b),1.794+r*sin(a),.019))
        sweep("Ribbon",path,s.flame)
        for i in range(4):
            x=.127+.024*i
            s.cord("Stitch",[(x,-.225,.793),(x+.01,-.22,.833)],.004,s.cream,0)
    elif name=="Brokker":
        for d in [-1,1]:
            for i in range(8):
                u=i/7
                x=d*(.278+u*.242)
                sweep("Spur",[(x,-.269,1.29-.2*u,.039,.055),
                    (x+d*.076,-.309,1.056-.19*u,.04,.066),
                    (x+d*.134,-.324,.7-.26*u+.125*sin(i*3.7),.002,.002)],
                    s.lake if i%3 else "184554",axis=(0,1,0))
            for i in range(3):
                sweep("Throat plume",[(d*.056,-.278,1.501,.046,.058),
                      (d*.078,-.334,1.343,.053,.079),
                      (d*(.09+.045*i),-.343,1.14+.081*i,.002,.002)],
                      s.cream,axis=(0,1,0))
    elif name=="Wumbus":
        for d in [-1,1]:
            for j in range(8):
                u=j/7
                sweep("Guard hair",[(d*(.512+.16*u),-.285,1.63-.54*u,.091,.105),
                     (d*(.674+.203*u),-.398,1.571-.52*u,.106,.117),
                     (d*(.795+.2*u+.026*sin(j*41)),-.374,1.49-.598*u,.003,.003)],
                     s.nut if j%3 else "78362a",axis=(0,1,0))
            for j in range(5):
                sweep("Forelock",[(d*.163,-.302,2.023,.069),(d*(.119+j*.058),-.341,2.125,.065),
                      (d*(.096+j*.077),-.311,2.199-.021*j,.001)],s.nut)
            for j in range(2):
                sweep("Brow horn",[(d*(.098+j*.099),-.554,2.026,.055),
                      (d*(.121+j*.097),-.562,2.116-.033*j,.041),
                      (d*(.15+j*.11),-.515,2.199-.04*j,.003)],s.shell)
        for i in range(5):
            sweep("Chin tuft",[(.052*i-.098,-.747,1.58,.044),
                 (.062*i-.106,-.741,1.53,.048),(.063*i-.124,-.689,1.425+.033*abs(i-2),.002)],s.nut)
    elif name=="Mygr":
        for d in [-1,1]:
            for j in range(2):
                sweep("Ear plume",[(.181+d*.194,-.052,1.686,.028),
                    (.181+d*(.238+.044*j),-.043,1.829,.024),
                    (.181+d*(.234+.11*j),-.021,1.996-j*.063,.001)],s.ink)
            for j in range(3):
                s.cord("Whisker",[(.181+d*.075,-.371,1.385+.013*j),
                    (.181+d*.23,-.354,1.386+j*.024),
                    (.181+d*.337,-.308,1.36+j*.046)],.002,s.cream)
        for i in range(5):
            sweep("Tail tuft",[(-.422,.17,1.762,.055),
                  (-.287,.106,1.779-.022*i,.041),(-.202,.038,1.758-.027*i,.001)],s.ink)
        for i in range(3):
            s.cord("Stitch",[(-.253,-.272,1.141-.025*i),(-.171,-.304,1.153-.025*i)],.005,s.cream,0)


def variant(fit):
    if fit=="Braidman":
        cut("Wind collar",[(0,0,1.226,.346,.235),(0,0,1.265,.354,.25),
             (0,0,1.374,.246,.211),(0,0,1.45,.176,.161)],[s.gold,s.red,s.wine],
             n=42,pleat=.055,wave=-.035)
        for i in [0,1]:
            sweep("Wind panel",[(-.103,.008,1.327,.051,.133),(-.372,.118,1.221,.082,.217),
                (-.539,.171,1.167+i*.154,.052,.132),(-.874+.202*i,.297,.854+i*.454,.002,.002)],
                [s.wine,s.red,s.flame],axis=(0,1,0))
    if fit=="Brokker":
        for i in range(5):
            sweep("Winter crest",[(0,-.092,2.189,.073),(.033*i-.052,.019,2.267,.077),
                  (.064*i-.096,.203,2.597-.062*i,.002)], s.cream if i%2 else s.red)
    if fit=="Mygr":
        for i in range(2):
            sweep("Swallowtail",[(-.13,.071,.929,.064,.102),(-.287,.085,.747,.093,.181),
                   (-.521,.128,.778-.233*i,.064,.133),(-.847,.23,.574-.358*i,.002,.002)],
                   [s.dark,s.red,s.wine],axis=(0,1,0))
    if fit=="Wumbus":
        cut("Market wrap",[(0,0,.432,.807,.628),(0,0,.511,.812,.634),
             (0,0,.54,.802,.625),(0,0,.789,.733,.607),(0,0,1.29,.727,.622),
             (0,0,1.472,.571,.462)], [s.blue,s.cream,s.lake,s.blue,s.lake],
             pleat=.04,wave=-.045,n=64)
        for d in [-1,1]:
            s.cord("Market brace",[(d*.427,-.49,1.195),(d*.529,-.388,1.72),
                 (d*.514,-.019,1.875),(d*.53,.317,1.599)],.071,s.lake)


def group(name, ob):
    key=ob.name.split('.')[0]
    if key=="Knot" and name in sockets:
        return None
    if key=="Fired river clay" and name in sockets:
        if name=="Mygr" and ob.data.vertices[0].co.y < -.45:
            return "carbine"
        return "face" if name=="Braidman" and ob.data.vertices[0].co.z>1.4 else None
    groups={
        "face":"Kohl|Eye|Iris|Amber|Light|Pupil|Brush brow|Brow|Worried brow|Mask|Jade eye|Glint|Glint|Eye socket|Eye|Smile|Freckle|Nose|Mouth|Lip|Whisker",
        "braid":"Coiled braid|Braid band|Braid tie|Ribbon|Flyaway|Fringe|Temple lock|Hair",
        "cape":"Rain cape|Rolled hood",
        "staff":"Sounding pole",
        "coat":"Indigo coat|Wound girdle|Tassel|Stitch|Split shorts|Girdle|Crossed coat|Standing collar|Collar|Near sleeve",
        "boots":"Boot|Sole|Boot wrap",
        "pants":"Linen breeches",
        "crest":"Wind crest",
        "wings":"Primary|Covert|Folded wing|Spur",
        "post":"Letter|Letter pouch|Courier strap",
        "apron":"Potter's quilt|Cinch|Quilting|Minnow|Tail|Dot|Apron strap",
        "cup":"Tea bowl",
        "ruff":"Ruff|Forelock|Elbow fur|Guard hair|Chin tuft|Brow horn",
        "tail":"Signal tail|Tail tuft",
        "coat_tails":"Split tailcoat",
        "carbine":"Cell|Grip|Receiver|Tube",
        "tufts":"Ear plume|Tufted ear|Ear velvet|Whisker plume",
        "crown":"Watershed|Spring|Branch|Stream|Rill|Dapple",
        "ears":"Fan|Lining|Volute",
        "trunk":"Trunk|Nostril",
        "jewelry":"Braid|Bell cuff|Knot|Fired river clay",
    }
    for slot, names in groups.items():
        if key in names.split("|"):
            return slot
    return "body"


def shape(fit, key, p):
    """Line of action applied to all matching pieces, including sockets."""
    x,y,z=p.T
    if fit=="Braidman":
        if key in ("Face","Ear","Kohl","Eye","Pupil","Light","Iris","Nose","Freckle","Brush brow","Smile","Fringe","Temple lock","Hair","Braid band","Flyaway","Fired river clay"):
            x*=.902
            if key in ("Kohl","Eye","Iris","Pupil","Light"):
                z[:]=1.552+(z-1.552)*.675+abs(x)*.081
        if key=="Rain cape":
            lower=np.clip((1.37-z)/.34,0,1)
            x*=1+.15*lower
            z+=x*.182*lower
        if key=="Linen breeches":
            x*=.885
        z+=np.minimum(z,.855)*.16
    if fit=="Brokker":
        if key in ("Eye","Amber","Iris","Light","Mask","Brow"):
            y[:]=-.298+(y+.284)*.951
            z[:]=2.111+(z-2.112)*.858
        x*=.884
        y-=.243*np.clip((z-1.7)/.289,0,1)**2
        if key in ("Lower bill","Upper bill","Bill seam"):
            y-=np.clip(-y-.59,0,.7)*.382
        if key in ("Wind crest","Winter crest"):
            y+=.32*np.clip((y+.415)/.544,0,1)
        if key in ("Spur","Primary","Covert"):
            z-=.119*np.clip((1.2-z),0,1)
            x+=np.sign(x)*.049*np.sin(z*4.9)
        z+=.167*np.minimum(z/.832,1)
    if fit=="Wumbus":
        if key in ("Head","Nose","Lip","Mouth","Muzzle","Chin","Chin tuft","Mask","Kohl","Pupil","Iris","Light","Eye","Worried brow"):
            y-=.046
            if key in ("Kohl","Pupil","Iris","Light","Eye"):
                z[:]=1.825+(z-1.825)*.739
        x*=1.045
        z*=.99
    if fit=="Mygr":
        if key in ("Kohl","Jade eye","Pupil","Glint"):
            z[:]=1.477+(z-1.477)*.715
        lean=np.clip((z-.866)/.539,0,1)
        if key not in ("Tail tuft","Signal tail","Receiver","Tube","Cell","Fired river clay","Grip","Fist","Finger","Far palm"):
            x+=.144*lean
            y-=.107*lean
        if key in ("Receiver","Tube","Cell","Fired river clay","Grip","Fist","Finger","Far palm"):
            y-=.085
            x+=.044
        if key in ("Far palm","Far arm"):
            z+=.038
            if key=="Far arm":
                y-=.114*np.clip((-y-.182)/.24,0,1)
                x+=.039
        if key=="Far arm":
            x+=.027
        if key=="Far palm":
            y+=.045
        if key=="Near arm":
            y-=.062
        if key=="Signal tail" or key=="Tail tuft":
            x+=.16*lean
        if key in ("Signal tail","Tail tuft"):
            x-=.096*lean
            z+=.163*lean
        z+=.241*np.clip(z/.849,0,1)
    return p


def write_part(fit,slot,key,objects,graph, *, transform=shape):
    # Separate primitives retain indexed paint regions. No camera or lighting is exported.
    doc,buf=kit.empty(),bytearray()
    def attr(a, kind, bounds=False):
        idx=len(doc["accessors"])
        a=np.ascontiguousarray(a,dtype="<u4" if kind=="SCALAR" else "<f4")
        assert np.isfinite(a).all()
        doc["bufferViews"].append(dict(buffer=0,byteOffset=len(buf),byteLength=a.nbytes))
        buf.extend(a.tobytes())
        meta=dict(bufferView=idx,componentType=5125 if kind=="SCALAR" else 5126,count=len(a),type=kind)
        if bounds:
            meta.update(min=a.min(0).tolist(), max=a.max(0).tolist())
        doc["accessors"].append(meta)
        return idx

    positions=[]
    by_paint=defaultdict(list)
    for obj in objects:
        ob=obj.evaluated_get(graph)
        m=ob.data
        p=np.empty(len(m.vertices)*3,dtype=np.float32)
        m.vertices.foreach_get("co",p)
        t=np.array(ob.matrix_local)
        p=p.reshape(-1,3)@t[:3,:3].T+t[:3,3]
        p=transform(fit,obj.name.split('.')[0],p)
        m.calc_loop_triangles()
        tris=np.empty(len(m.loop_triangles)*3,dtype=np.int32)
        ids=np.empty(len(m.loop_triangles),dtype=np.int32)
        m.loop_triangles.foreach_get("vertices",tris)
        m.loop_triangles.foreach_get("material_index",ids)
        tris=tris.reshape(-1,3)+len(positions)
        for i in np.unique(ids):
            pigment=m.materials[i].name.split(".")[0]
            if pigment not in tokens:
                tokens[pigment]="accent_"+pigment
                swatches[tokens[pigment]]=pigment
            by_paint[tokens[pigment]].extend(tris[ids==i])
        positions.extend(p)
    p=np.asarray(positions)
    # Convert from Blender to glTF's right-handed, Y-up basis.
    p=p[:,[0,2,1]]*[1,1,-1]
    normals=np.zeros_like(p)
    for token,grouped in by_paint.items():
        tri=np.asarray(grouped)
        a,b,c=p[tri].transpose(1,0,2)
        cross=np.cross(b-a,c-a)
        valid=np.linalg.norm(cross,axis=1)>1e-12
        by_paint[token]=tri[valid]
        for i in range(3):
            np.add.at(normals,tri[valid,i],cross[valid])
    mag=np.linalg.norm(normals,axis=1)
    normals[mag<1e-12]=(0,1,0)
    normals/=np.linalg.norm(normals,axis=1)[:,None]
    attrs=dict(POSITION=attr(p,"VEC3",True),NORMAL=attr(normals,"VEC3"))
    # Portable approximation of the wash. Object-space colors multiply the
    # editable pigment rather than baking the chosen fabric into a texture.
    lum=normals @ np.array([-.615,.712,.334])
    speckle=np.sin(p @ [18.,7.,31.])*np.cos(p @ [-66.,28.,4.])
    amount=np.clip((lum+.075*speckle-.025)*4,0,1)
    colored=np.array([.577,.563,.739])+amount[:,None]*[.395,.389,.215]
    colored=np.clip(colored+.035*speckle[:,None],0,1)
    attrs["COLOR_0"]=attr(colored,"VEC3")
    prim=[]
    for token,tri in by_paint.items():
        if not len(tri):
            continue
        prim.append(dict(attributes=attrs, indices=attr(tri.flatten(),"SCALAR"),material=len(prim)))
        doc["materials"].append(kit.paint(token,swatches[token]))
    doc["meshes"].append(dict(name=key,primitives=prim))
    doc["nodes"].append(dict(name=key,mesh=0,extras=dict(fit=fit,slot=slot,part=key)))
    doc["scenes"][0]["nodes"]=[0]
    file=f"parts/{key}.glb"
    kit.save(LIB/file,doc,buf)
    catalog["parts"][key]=dict(path=file,fit=fit,slot=slot)


def build():
    if not bpy.app.background:
        raise RuntimeError("Use blender -b")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s.scene=bpy.context.scene
    s.surveyor()
    s.courier()
    s.potter()
    s.guard()
    s.epiphant(False)
    s.epiphant(True)
    bundles={}
    for fit,root in list(s.roots.items()):
        s.root=root
        detail(fit)
        bpy.context.view_layer.update()
        groups=defaultdict(list)
        for obj in sorted(root.children,key=lambda ob:ob.name):
            k=group(fit,obj)
            if k:
                groups[k].append(obj)
        # The ring is sewn onto the letter pouch. A bare Brokker chest has
        # no host for a floating clasp, so the pouch stays on this fit.
        optional=set("clasp braid crest ruff crown jewelry".split())
        spec=catalog["fits"][fit]=dict(slots={},optional=[])
        for k,objects in groups.items():
            key=fit+"."+k
            spec["slots"][k]=key
            if k in optional:
                spec["optional"].append(k)
            bundles[key]=(fit,k,objects)
        if fit in sockets:
            x,y,z,r=sockets[fit]
            x,y,z=shape(fit,"socket",np.array([[x,y,z]]))[0]
            spec["socket"]=dict(translation=[x,z,-y],scale=[r]*3)
            spec["slots"]["clasp"]="clasp.river"
            spec["optional"].append("clasp")
            k=dict(Braidman="cape",Brokker="crest",Wumbus="apron",Mygr="coat_tails")[fit]
            s.actor("extra_"+fit,0,0)
            variant(fit)
            bpy.context.view_layer.update()
            bundles[fit+"."+k+".wind"]=(fit,k,list(s.root.children))
    for kind in ("river","star","tassel"):
        s.actor(kind,0,0)
        if kind=="river":
            s.pendant(0,0,0,1.)
            for ob in s.root.children:
                if ob.name.startswith("Knot"):
                    ob.hide_render=True
            s.cord("Lashing",[(0,0,1.67),(0,-.265,.92),(0,0,.44)],.18,s.gold)
        if kind=="star":
            for j in range(6):
                a=tau*j/6
                sweep("Ray",[(0,0,0,.35),(.512*sin(a),0,.512*cos(a),.39),
                    (1.35*sin(a),0,1.35*cos(a),.004)],s.cream,n=5,sub=0)
            s.egg("Pearl",(0,-.32,0),(.452,.281,.452),s.gold)
        if kind=="tassel":
            s.ring((0,0,.089),.804,s.gold)
            for i in [-1,0,1]:
                sweep("Thread",[(.19*i,0,-.42,.155),(.39*i,-.52,-1.734,.265),
                       (.57*i,-.647,-3.661+.771*abs(i),.013)],s.red if i else s.gold)
        bpy.context.view_layer.update()
        bundles["clasp."+kind]=("clasp","clasp",[ob for ob in s.root.children if not ob.name.startswith("Knot")])
    graph=bpy.context.evaluated_depsgraph_get()
    for key,(fit,k,objects) in bundles.items():
        write_part(fit,k,key,objects,graph)
    catalog["palettes"]={
        "ford":swatches,
        "snow":dict(swatches,red="8dc1bb",flame="e6b1b5",blue="60748c",wine="70748a",
           lake="6e929b",dark="484361",cream="fff5df",hair="55465a",jade="ebb6a6",
           gold="f7daa3",honey="b3d3ca",rust="865462",pine="496b7b",reed="9cc6bc",
           larch="e1e3c1",plum="694762",saffron="efb378",mint="d2eee5"),
        "dusk":dict(swatches,red="a74550",blue="3b3559",pine="45425b",reed="97836e",
            lake="65668a",honey="da7548",plum="453350",wine="612e54",gold="eda35f"),
    }
    (LIB/"catalog.json").write_text(json.dumps(catalog,indent=2)+"\n")
    print(f"Wrote {len(bundles)} parts")

if __name__=="__main__":
    build()
