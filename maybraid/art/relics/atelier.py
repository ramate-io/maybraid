"""Blender 4.3. Assemble independent equipment parts, export GLBs, then paint a proof."""
import bpy, sys, json
from pathlib import Path
from math import pi, tau, sin, cos, sqrt
from mathutils import Vector
from types import SimpleNamespace

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
MODE,DEST=sys.argv[sys.argv.index('--')+1:][:2]
OUT=Path(DEST).resolve()
OUT.mkdir(exist_ok=True, parents=True)
sys.path.insert(0,str(HERE.parent/'characters/ford/wash'))
sys.path.insert(0,str(HERE))
import wash
wash.setup(SimpleNamespace(samples=4,width=2640))
sc=wash.sc
sc.render.threads_mode='FIXED'
sc.render.threads=4
sc.render.image_settings.file_format='PNG'
sc.render.resolution_y=1800
sc.render.film_transparent=False
sc.world=bpy.data.worlds.new('Indigo paper')
sc.world.color=wash.rgb('102733')[:3]
ink='1c263b'
coal='293348'
chalk='ffefce'
gold='ecb85a'
brass='ae683b'
mint='74e5d0'
ice='c7fff5'
wine='882e40'
red='df5534'
slate='557282'
blue='265e70'
parts={}
catalog=[]
def mesh(key, vertices, faces, c):
    v,f,m=parts.setdefault(key,([],[],[]))
    offset=len(v)
    v.extend(vertices)
    for i,face in enumerate(faces):
        f.append(tuple(j+offset for j in face))
        m.append(c if isinstance(c,str) else c[i%len(c)])
def join(key,rings,c,close=False,cap=False):
    n=len(rings[0])
    faces=[]
    for j in range(len(rings)-1):
        for k in range(n if close else n-1):
            i=j*n+k
            h=j*n+(k+1)%n
            faces.append((i,h,h+n,i+n))
    if cap: faces.extend([list(reversed(range(n))),list(range(n*(len(rings)-1),n*len(rings)))])
    mesh(key,[v for ring in rings for v in ring],faces,c)
def wire(key,path,r,c,sides=7,loop=False):
    p=list(map(Vector,path))
    if loop: p.append(p[0])
    rings=[]
    axis=Vector((0,1,0))
    for i,v in enumerate(p):
        d=(p[min(i+1,len(p)-1)]-p[max(i-1,0)]).normalized()
        if abs(axis.dot(d))>.98: axis=Vector((1,0,0))
        axis=(axis-d*axis.dot(d)).normalized()
        b=d.cross(axis)
        w=r if isinstance(r,(int,float)) else r[i]
        rings.append([v+(axis*cos(tau*k/sides)+b*sin(tau*k/sides))*w for k in range(sides)])
    join(key,rings,c,True,True)
def circle(key,x,y,z,r,w,c,aspect=1,n=30):
    wire(key,[(x+cos(tau*i/n)*r,y,z+sin(tau*i/n)*r*aspect) for i in range(n)],w,c,6,True)
def prism(key,poly,y,depth,c):
    # Face in the XZ plane, with a narrow bevel.
    pts=list(poly)
    if sum(a*d-b*c1 for (a,b),(c1,d) in zip(pts,pts[1:]+pts[:1]))<0: pts.reverse()
    x=sum(p[0] for p in pts)/len(pts)
    z=sum(p[1] for p in pts)/len(pts)
    join(key,[[(x+(u-x)*k,y+t*depth,z+(v-z)*k) for u,v in pts] for t,k in
        [(0.5,.93),(.39,1),(-.39,1),(-.5,.93)]],c,True,True)
def box(key,x,y,z,w,d,h,c):
    prism(key,[(x-w/2,z-h/2),(x+w/2,z-h/2),(x+w/2,z+h/2),(x-w/2,z+h/2)],y,d,c)
def gem(key,x,y,z,w,h,c):
    prism(key,[(x-w,z),(x,z-h),(x+w,z),(x,z+h)],y,w*.48,c)
def text(label,x,z,size,c,serif=False):
    f=bpy.data.curves.new('Caption','FONT')
    f.font=fonts[serif]
    f.body=label
    f.align_x='CENTER'
    f.align_y='CENTER'
    f.size=size
    f.space_character=1.12 if not serif else 1
    o=bpy.data.objects.new(label,f)
    sc.collection.objects.link(o)
    o.location=(x,-3,z)
    o.rotation_euler.x=pi/2
    f.materials.append(wash.wash(c,'paper'))
lights={}
def exhibit(name,x,z,yaw,fit=None,adapt=None, sockets=None,finish=None):
    root=bpy.data.objects.new(name,None)
    sc.collection.objects.link(root)
    objects=[]
    def luminous(code):
        return (finish or name) in ('Nautilus','Comet','Quarry') and code in (mint,ice,'ffc674','fff496')
    for key,(v,f,m) in parts.items():
        data=bpy.data.meshes.new(key)
        data.from_pydata(v,[],f)
        data.update()
        ob=bpy.data.objects.new(name+' / '+key,data)
        sc.collection.objects.link(ob)
        ob['slot']=key
        ob['design']=name
        ob.parent=root
        colors=list(dict.fromkeys(m))
        for code in colors:
            label=('light.' if luminous(code) else 'glb.')+code
            mat=bpy.data.materials.get(label) or bpy.data.materials.new(label)
            if luminous(code):
                mat.use_nodes=True
                shader=mat.node_tree.nodes.get('Principled BSDF')
                shader.inputs['Base Color'].default_value=wash.rgb(code)
                shader.inputs['Emission Color'].default_value=wash.rgb(code)
                shader.inputs['Emission Strength'].default_value=2.8
            mat.diffuse_color=wash.rgb(code)
            mat['srgb']=code
            mat.metallic=.52 if code in (brass,gold) else .03
            mat.roughness=.54
            data.materials.append(mat)
        for face,color in zip(data.polygons,m):
            face.material_index=colors.index(color)
        objects.append(ob)
    parts.clear()
    if fit is not None:
        i,palette=fit
        bpy.ops.object.select_all(action='DESELECT')
        bpy.ops.import_scene.gltf(filepath=str(HERE.parent/'characters/ford/wash/kin/models'/f'Braidman-{i}.glb'))
        for ob in list(bpy.context.selected_objects):
            key=ob['slot']
            if key not in ('body','head','hair','pants','boots','coat') or ('hood' in {item['slot'] for item in objects} and key=='hair'):
                bpy.data.objects.remove(ob,do_unlink=True)
                continue
            ob.parent=root
            if key in ('body','pants','boots','coat'):
                for slot in ob.material_slots:
                    m=slot.material.copy()
                    tag=m.name.split('_')[0]
                    if tag!='skin':
                        color=palette.get(key,palette.get(tag,palette['base']))
                        m.diffuse_color=wash.rgb(color)
                        m['srgb']=color
                        if m.use_nodes:
                            for node in m.node_tree.nodes:
                                if node.type=='BSDF_PRINCIPLED': node.inputs['Base Color'].default_value=wash.rgb(color)
                    slot.material=m
            objects.append(ob)
    bpy.ops.object.select_all(action='DESELECT')
    if adapt:
        for ob in objects:
            adapt(ob)
    for key,pos in (sockets or {}).items():
        socket=bpy.data.objects.new(name+' / '+key,None)
        sc.collection.objects.link(socket)
        socket.parent=root
        socket.location=pos
        socket['socket']=key
        socket.select_set(True)
    for ob in objects+[root]: ob.select_set(True)
    bpy.context.view_layer.objects.active=root
    bpy.ops.export_scene.gltf(filepath=str(OUT/(name+'.glb')),export_format='GLB',use_selection=True,
        export_extras=True,export_yup=True,export_animations=False)
    catalog.append(dict(asset=name+'.glb',slots=[ob['slot'] for ob in objects]))
    for ob in objects:
        for slot in ob.material_slots:
            code=slot.material['srgb']
            if luminous(code) and code not in lights:
                lights[code]=wash.wash(code).copy()
                for node in lights[code].node_tree.nodes:
                    if node.type=='EMISSION': node.inputs[1].default_value=3.2
            slot.material=lights[code] if luminous(code) else wash.wash(code)
    root.location=(x,0,z)
    root.rotation_euler.z=yaw
    return root
fonts=[bpy.data.fonts.load(str(ROOT/'assets/fonts'/s)) for s in ['barlow/BarlowSemiCondensed-SemiBold.ttf','noto/NotoSerif-Regular.ttf']]
if __name__=='__main__':
    exec((HERE/(MODE+'.py')).read_text())
    (OUT/(MODE+'.json')).write_text(json.dumps(catalog,indent=2))
    bpy.ops.object.camera_add(location=(0,-16,0))
    cam=sc.camera=bpy.context.object
    cam.rotation_euler.x=pi/2
    cam.data.type='ORTHO'
    cam.data.ortho_scale=span
    sc.render.resolution_y=round(2640*height/span)
    sc.render.filepath=str(OUT/(MODE+'.png'))
    if MODE=='arsenal':
        sc.use_nodes=True
        tree=sc.node_tree
        tree.nodes.clear()
        source=tree.nodes.new('CompositorNodeRLayers')
        glow=tree.nodes.new('CompositorNodeGlare')
        glow.glare_type='FOG_GLOW'
        glow.threshold=1.15
        glow.quality='HIGH'
        glow.size=7
        target=tree.nodes.new('CompositorNodeComposite')
        tree.links.new(source.outputs['Image'],glow.inputs['Image'])
        tree.links.new(glow.outputs['Image'],target.inputs['Image'])
    for f in fonts: f.pack()
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT/(MODE+'.blend')),compress=True)
    bpy.ops.render.render(write_still=True)
