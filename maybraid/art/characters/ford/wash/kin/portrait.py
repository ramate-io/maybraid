"""Render the assembled glTF parts in Blender and optionally save the scene."""
from pathlib import Path
import argparse, sys, json, random
from math import pi
import bpy
from mathutils import Vector
HERE=Path(__file__).resolve().parent
sys.path[:0]=[str(HERE),str(HERE.parent)]
import wash as w

cli=argparse.ArgumentParser()
cli.add_argument("view")
cli.add_argument("--width",type=int,default=1540)
cli.add_argument("--samples",type=int,default=4)
cli.add_argument("--save",action="store_true")
cli.add_argument("--out",type=Path,default=HERE/"plates")
args=cli.parse_args(sys.argv[sys.argv.index("--")+1:])
args.out.mkdir(exist_ok=True,parents=True)
w.setup(args)
scene=w.sc
catalog=json.loads((HERE/"library/catalog.json").read_text())
rng=random.Random(9)

def model(fit,i,x,z,yaw,scale=1,plain=False,solo=False):
    source=HERE/"models"/f"{fit}-{i}.glb"
    bpy.ops.object.select_all(action="DESELECT")
    bpy.ops.import_scene.gltf(filepath=str(source))
    objects=list(bpy.context.selected_objects)
    root=bpy.data.objects.new(catalog["fits"][fit]["members"][i],None)
    scene.collection.objects.link(root)
    root.location=(x,0,z)
    root.rotation_euler.z=yaw
    root.scale=(scale,)*3
    root.empty_display_size=.021
    for ob in objects:
        ob.parent=root
        if (solo and ob["slot"]!="hide") or (args.view!="travelers" and (ob["slot"]=="staff" or (i==1 and ob["slot"]=="tail"))):
            ob.hide_render=True
            ob.hide_set(True)
        if plain:
            ob.data.materials.clear()
            ob.data.materials.append(clay)
            for f in ob.data.polygons:
                f.material_index=0
                f.use_smooth=True
        else:
            for slot in ob.material_slots:
                slot.material=w.wash(slot.material["srgb"])
    return root


def crop(root,x,unit):
    # A reversible shape key folds overhanging edges behind the paper border.
    bpy.context.view_layer.update()
    for ob in root.children:
        M=ob.matrix_world
        if all(abs((M@Vector(p)).x-x)<unit*.5 for p in ob.bound_box):
            continue
        inv=M.inverted()
        ob.shape_key_add(name="Basis")
        clip=ob.shape_key_add(name="Frame edge")
        for p in clip.data:
            v=M@p.co
            if abs(v.x-x)>unit*.5:
                v.x=max(x-unit*.5,min(x+unit*.5,v.x))
                p.co=inv@v
        clip.value=1

def textline(line,x,z,size,color,y=-4.3):
    curve=bpy.data.curves.new(line,"FONT")
    curve.body=line
    curve.size=size
    curve.space_character=1.25
    curve.align_x='CENTER'
    curve.align_y='CENTER'
    ob=bpy.data.objects.new(line,curve)
    scene.collection.objects.link(ob)
    ob.location=(x,y,z)
    ob.rotation_euler.x=pi/2
    curve.materials.append(w.wash(color,"paper"))


def frame(x,y,z,wid,h,c):
    w.shape([(x,z),(x+wid,z),(x+wid,z+h),(x,z+h)],y,c)


def finish():
    for mat in list(bpy.data.materials):
        if mat.users==0:
            bpy.data.materials.remove(mat)
    for area in bpy.context.screen.areas:
        if area.type=="VIEW_3D":
            v=area.spaces.active
            v.region_3d.view_perspective="CAMERA"
            v.region_3d.view_camera_zoom=15
            v.shading.color_type="MATERIAL"
            v.overlay.show_overlays=False
    w.finish()


def portraits(fit):
    unit,center,angles,shift={
        "Braidman":(.815,1.842,[.435,-.19,-.664],[.081,0,.018]),
        "Brokker":(1.455,2.137,[-.876,.628,-.688],[.243,-.151,.174]),
        "Wumbus":(1.793,1.689,[.484,.055,-.594],[-.225,0,.25]),
        "Mygr":(1.048,1.793,[.477,-.141,-.735],[-.414,-.236,-.012]),
        "Epiphant":(4.266,1.749,[.533,-.163,-.701],[-.201,.117,.201]),
        "Bikanwarda":(4.065,1.723,[.542,-.129,-.615],[-.197,.093,.207])
    }[fit]
    if args.view.endswith("-detail"):
        unit,center,angles,shift=(2.23,1.617,[.353,-.188,-.632],[-.33,.139,.743])
        if fit=="Bikanwarda":
            unit,center=2.49,1.853
            shift[-1]=.823
            angles[-1]=-.735
    if args.view=="study":
        unit,center,angles,shift=(.577,1.82,[.316]*3,[-.018]*3)
    w.stage(3*unit,center,.379)
    for i,base in enumerate(["e1b897","91afab","bb8d82"]):
        x=unit*(i-1)
        frame(x-.51*unit,6+i*.01,center-unit,unit*1.017,2*unit,base)
        w.ellipse(x-unit*.066,center+.036*unit,.406*unit,.408*unit,5.41,
                  ["f6d7a9","bed4bd","e7ae92"][i],.007,144)
        for j in range(18):
            u=rng.uniform(-.478,.478)
            v=rng.uniform(-.281,.504)
            r=unit*rng.uniform(.001,.0046)
            w.ellipse(x+u*unit,center+v*unit,r,r,4.276,"ffedc6",.177,7)
        if args.view in ("Epiphant","Bikanwarda"):
            w.ellipse(x,-.012,1.38,.053,3.77,["af7460","688e83","8a5f5a"][i],.134,57)
        crop(model(fit,i,x+shift[i],0,angles[i]),x,unit)
        frame(x-.5*unit,-4,center-.574*unit,unit,.103*unit,"f6ebd7")
        textline(catalog["fits"][fit]["members"][i].upper(),x,center-.52*unit,
                 .042*unit,"513947")
        if i:
            frame(x-.505*unit,-4.1,center-.65*unit,unit*.01,unit*1.3,"f6ebd7")
    finish()


def plain_setup():
    global clay
    clay=bpy.data.materials.new("Unglazed")
    clay.use_nodes=True
    shader=clay.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value=(.45,.441,.401,1)
    shader.inputs["Roughness"].default_value=.88
    scene.cycles.max_bounces=2
    scene.world=bpy.data.worlds.new("Slate")
    scene.world.color=(.118,.149,.162)
    for x,y,z,energy,size in [(-3,-4,6,560,4),(3,-4,3.5,182,4),(0,3,4,530,3)]:
        bpy.ops.object.light_add(type='AREA',location=(x,y,z))
        ob=bpy.context.object
        ob.rotation_euler=(Vector((0,0,1))-ob.location).to_track_quat('-Z','Y').to_euler()
        ob.data.energy=energy
        ob.data.size=size


if args.view=="travelers":
    w.stage(9.12,1.226,1.114)
    scene.camera.data.sensor_fit="HORIZONTAL"
    frame(-6,6,-5,12,12,"f8edd6")
    for i in range(3):
        z=(1-i)*3.24
        for fit, x, yaw, radius in [
            ("Braidman",-2.972,.32,.48), ("Brokker",-1.361,-.815,.33),
            ("Wumbus",.619,.211,.988), ("Mygr",2.841,-.516,.761)]:
            model(fit,i,x,z,yaw)
            w.ellipse(x,z-.016,radius,.038,2.611,"c8ab97",.155,37)
            textline(catalog["fits"][fit]["members"][i].upper(),x,z-.202,.094,"664853")
    finish()
elif args.view=="hide":
    plain_setup()
    w.stage(12.45,1.136,.249,.066)
    for i,angle in enumerate([.63,pi/2,-2.56]):
        model("Epiphant",0,(i-1)*4.16-.13,0,angle,plain=True,solo=True)
    finish()
elif args.view=="planes":
    plain_setup()
    w.stage(2.073,1.828,.331)
    for i,angle in enumerate([.34,.975,-.319]):
        crop(model("Braidman",i,(i-1)*.691,0,angle,plain=True),(i-1)*.691,.691)
    finish()
else:
    portraits("Braidman" if args.view=="study" else args.view.removesuffix("-detail"))
