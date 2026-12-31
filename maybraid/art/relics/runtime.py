"""blender -b --factory-startup --python-exit-code 1 -P maybraid/art/relics/runtime.py

Bake garments to the Kin bind space and convert weapon sockets to the
receiver's +Y bore. Sources remain the same as the Blender design plates.
"""
from pathlib import Path
import sys
import struct

HERE = Path(__file__).resolve().parent
sys.argv = [__file__, '--', 'runtime', str(HERE)]
__name__ = 'runtime'
exec((HERE/'atelier.py').read_text())
exec((HERE/'fittings.py').read_text())
assets = ROOT/'assets'
guns = assets/'items/guns/relics'
guns.mkdir(exist_ok=True, parents=True)


def smooth(x):
    t = min(1., max(0., x))
    return t*t*(3-2*t)


def bind(key, x, y):
    # Keep hoods on the head, rigid shells on the chest and the belt
    # on the pelvis. Skirts share the swing of both legs across the centre.
    if key in ('hood','veil'):
        return (2,0,0,0,255,0,0,0)
    if key in ('belt','buckle'):
        return (0,0,0,0,255,0,0,0)
    if key in ('embroidery','skirt','cargo','tassets'):
        leg = round(234*smooth((.44-y)/.11))
        left = round(leg*smooth((x+.056)/.112))
        return (0,3,6,0,255-leg,leg-left,left,0)
    chest = round(255*smooth((y-.41)/.135)) if key in ('harness','umbilical','shawl') else 255
    return (1,0,0,0,chest,255-chest,0,0)


def garment(keys):
    xyz, rgb, skin, indices = [], [], bytearray(), []
    for key in keys:
        verts, faces, colors = parts[key]
        obj = bpy.data.meshes.new(key)
        obj.from_pydata(verts, [], faces)
        obj.calc_loop_triangles()
        lookup = {}
        for tri in obj.loop_triangles:
            color = colors[tri.polygon_index]
            light = .72+.28*abs(tri.normal.dot(Vector((-.4,-.63,.66))))
            for i in tri.vertices:
                # Share positions along a continuous course of cloth.
                k = (i, color)
                if k not in lookup:
                    lookup[k] = len(xyz)
                    u,v,w = verts[i]
                    p = (u/2.33062,(w-.0041475)/2.33062,-v/2.33062)
                    xyz.append(p)
                    rgb.append([q*light for q in wash.rgb(color)[:3]]+[1.])
                    skin.extend(bind(key,*p[:2]))
                indices.append(lookup[k])
        bpy.data.meshes.remove(obj)
    assert 0 < len(xyz) <= 100000
    return (struct.pack('<II',len(xyz),len(indices)) +
            b''.join(struct.pack('<3f', *p) for p in xyz) +
            b''.join(struct.pack('<4f', *p) for p in rgb) + skin +
            struct.pack(f'<{len(indices)}I', *indices))


# Slot order matches Upper and Lower in kin/recipe.rs.
packed = bytearray()
for name in ('Vesper','Thorn','Barley','Kestrel'):
    garments[name][2]()
    packed.extend(garment(cut[name]))
    packed.extend(garment((*lower[name], 'belt','buckle')))
    parts.clear()
(assets/'characters/kin/braidman.wear').write_bytes(packed)


def export_part(name, keys, anchor, length, size):
    # Blender (X,Y,Z) -> glTF (X,Z,-Y). Socket +Y points down the bore.
    verts, faces, shades = [], [], []
    for key in keys:
        points, polys, colors = parts[key]
        start = len(verts)
        verts.extend((y*size,(z-anchor[1])*size,(x-anchor[0])/length) for x,y,z in points)
        faces.extend(tuple(start+i for i in f) for f in polys)
        shades.extend(colors)
    data = bpy.data.meshes.new(name)
    data.from_pydata(verts,[],faces)
    data.update()
    # One primitive per socket, including ornament and inlaid stones.
    attr = data.color_attributes.new(name='Color',type='FLOAT_COLOR',domain='CORNER')
    for face, code in zip(data.polygons, shades):
        for i in face.loop_indices:
            attr.data[i].color = wash.rgb(code)
    ob = bpy.data.objects.new(name,data)
    sc.collection.objects.link(ob)
    bpy.ops.object.select_all(action='DESELECT')
    ob.select_set(True)
    bpy.context.view_layer.objects.active=ob
    bpy.ops.export_scene.gltf(filepath=str(guns/(name+'.glb')),export_format='GLB',
        use_selection=True,export_yup=True,export_vertex_color='ACTIVE',export_materials='NONE')
    bpy.data.objects.remove(ob,do_unlink=True)


def exhibit(name,x,z,yaw,sockets,finish):
    gx,gz = sockets['grip'][::2]
    bx,bz = sockets['barrel'][::2]
    tip = sockets['muzzle'][0]
    export_part(name+'-body',[k for k in parts if k!='barrel'],(gx,bz),bx-gx,1.2)
    export_part(name+'-barrel',['barrel'],(bx,bz),tip-bx,1.2)
    parts.clear()
    catalog.append({})
    return SimpleNamespace(rotation_euler=SimpleNamespace())


for recipe in json.loads((HERE/'fittings.json').read_text())['weapons']:
    gun(recipe,0,0)
