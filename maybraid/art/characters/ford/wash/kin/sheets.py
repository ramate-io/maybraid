"""Render the exported models, preserving the unframed meshes inside each scene."""
import argparse
from pathlib import Path
import math
import random
import sys
import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from atlas import GROUPS, HERE
import wash as w

cli = argparse.ArgumentParser()
cli.add_argument("group", choices=GROUPS)
cli.add_argument("--out", type=Path)
cli.add_argument("--samples", type=int, default=5)
cli.add_argument("--width", type=int, default=2400)
cli.add_argument("--save", action="store_true")
mode = cli.add_mutually_exclusive_group()
mode.add_argument("--all", action="store_true")
mode.add_argument("--faces", action="store_true")
args = cli.parse_args(sys.argv[sys.argv.index("--")+1:])
args.out = args.out or HERE/"atlas"/args.group
args.view = args.group + ("-range" if args.all else "-faces" if args.faces else "")
if args.faces and args.group=="shoal":
    cli.error("Use the range sheet for the two side-eyed fish.")
w.setup(args)
rng = random.Random(764)
names = GROUPS[args.group]


def pose(fit):
    if args.group=="beasts":
        return dict(Claber=.585, Sonyak=.49, Thumplus=.64, Caole=.711, Brenal=.77,
                    Croconot=.774).get(fit,.97)
    if fit in ("Lidder","Chupri","Kispar","Tapp"):
        return .996
    if fit in ("Spibmom","Lero"):
        return .673
    return dict(waders=.575, beasts=.97, uprights=.42, shoal=1.21)[args.group]


def figure(fit,i,x,z,angle,width,height):
    path = args.out/"models"/f"{fit}-{i}.glb"
    bpy.ops.object.select_all(action="DESELECT")
    bpy.ops.import_scene.gltf(filepath=str(path.resolve()))
    objects = list(bpy.context.selected_objects)
    root = bpy.data.objects.new(f"{fit} {i+1}", None)
    w.sc.collection.objects.link(root)
    root.rotation_euler.z = angle
    verts = []
    glints = []
    for ob in objects:
        ob.parent = root
        for idx,slot in enumerate(ob.material_slots):
            if args.faces and slot.material["pigment"]=="glint":
                glints.extend(tuple(f.center) for f in ob.data.polygons if f.material_index==idx)
            slot.material = w.wash(slot.material["srgb"])
        p = np.empty(len(ob.data.vertices)*3,dtype=np.float32)
        ob.data.vertices.foreach_get("co",p)
        verts.append(p.reshape(-1,3))
    if args.faces:
        crop_portrait(fit,root,objects,glints,x,z,angle,width)
        return
    a,b,c = np.concatenate(verts).T
    h = math.cos(angle)*a-math.sin(angle)*b
    scale = min(width/np.ptp(h),height/np.ptp(c))
    root.scale = (scale,)*3
    root.location = (x-scale*(h.min()+h.max())*.5,0,z-scale*c.min())
    w.ellipse(x,z-.005,.407*scale*np.ptp(h),.021,2.36,"b9a193",.102,52)


def crop_portrait(fit,root,objects,glints,x,z,angle,width):
    # The highlights give a consistent camera target even as eyes change
    # height, spacing and distance from the rig origin.
    a,b,c = np.asarray(glints).T
    span = dict(Brodler=4.64,Dui=2.63,Spibmom=3.83,Topple=2.58,Kappler=2.86,
                Tipple=2.98,Claber=3.03,Croconot=2.96,Hars=3.75,Thumplus=2.94)
    scale = width/(np.ptp(a)*span.get(fit,3.41))
    root.scale = (scale,)*3
    root.location = (x+scale*b.mean()*math.sin(angle), 0, z-scale*c.mean())
    bpy.context.view_layer.update()
    for ob in objects:
        matrix = np.array(ob.matrix_world)
        mesh = ob.data
        p = np.empty(len(mesh.vertices)*3,dtype=np.float32)
        mesh.vertices.foreach_get("co",p)
        world = p.reshape(-1,3)@matrix[:3,:3].T+matrix[:3,3]
        before = world.copy()
        world[:,0] = world[:,0].clip(x-width*.5,x+width*.5)
        world[:,2] = world[:,2].clip(z-.427*width,z+.5*width)
        if np.array_equal(world,before):
            continue
        local = (world-matrix[:3,3])@np.linalg.inv(matrix[:3,:3]).T
        ob.shape_key_add(name="Basis")
        clip = ob.shape_key_add(name="Portrait frame")
        clip.data.foreach_set("co",local.astype(np.float32).ravel())
        clip.value = 1


def caption(label,x,z,r):
    curve = bpy.data.curves.new(label,"FONT")
    curve.body = label.upper()
    curve.size = r
    curve.space_character = 1.32
    curve.align_x = "CENTER"
    curve.align_y = "CENTER"
    ob = bpy.data.objects.new(label,curve)
    w.sc.collection.objects.link(ob)
    curve.materials.append(w.wash("543944","paper"))
    ob.location = (x,-4,z)
    ob.rotation_euler.x = math.pi/2


if args.all:
    cols, rows = (2,4) if len(names)==8 else (1,len(names))
    dx, dy = 3.6,1.43
else:
    cols = min(4,len(names)) if len(names)!=5 else 5
    rows = len(names)//cols
    dx,dy = (1.25,1.32) if args.faces else (1.48,1.73)
W,H = cols*dx,rows*dy
w.stage(W,H/2,H/W)
w.sc.camera.data.sensor_fit = "HORIZONTAL"
w.shape([(-W,-1),(W,-1),(W,H+1),(-W,H+1)],6,"f8edda")
for j,name in enumerate(names):
    x = dx*(j%cols+.5)-W/2
    z = H-dy*(j//cols+1)
    if args.faces:
        color=["efc4a0","96b5b2","d39586","ac9da9"][(j+j//cols)%4]
        w.shape([(x+u*dx,z+v*dy) for u,v in [(-.497,.12),(.497,.12),(.497,.994),(-.497,.994)]],5,color)
        w.ellipse(x,z+.72,.533,.533,4.51,["f8daaa","c7d5b7","ecc1a1","d4c5c4"][(j+j//cols)%4],.007,90)
        yaw = dict(waders=.58,beasts=.448,uprights=.294)[args.group]
        figure(name,1,x,z+.687,(-1 if j%2 else 1)*yaw,dx*.995,0)
    elif args.all:
        for i, yaw in enumerate([pose(name),-.352,-.9 if args.group=="beasts" else -1.248]):
            figure(name,i,x+1.141*(i-1),z+.26,yaw,1.096,1.038)
    else:
        color = ["efccaa","b9d1c5","e9b5a3","ccc4cf"][(j+j//cols)%4]
        w.ellipse(x,z+.861,.61,.608,4.88,color,.009,108)
        for k in range(13):
            r = rng.uniform(.002,.009)
            w.ellipse(x+rng.uniform(-.55,.55),z+rng.uniform(.52,1.4),r,r,4.18,"fff4dc",.18,9)
        figure(name,0,x,z+.312,pose(name),dx-.073,dy-.42)
    caption(name,x,z+(.082 if args.faces else .135),.061 if args.faces else .071)
for area in bpy.context.screen.areas:
    if area.type=="VIEW_3D":
        v=area.spaces.active
        v.region_3d.view_perspective="CAMERA"
        v.shading.color_type="MATERIAL"
        v.overlay.show_overlays=False
w.finish()
