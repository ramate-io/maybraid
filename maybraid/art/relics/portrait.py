"""Render a material close-up from the packed wardrobe scene."""
import bpy
from pathlib import Path
sc=bpy.context.scene
for obj in sc.objects:
    if obj.type=='FONT' or (obj.parent and obj.parent.name not in ['Thorn','Argent','Vesper']):
        obj.hide_render=True
for i,(key,yaw) in enumerate([('Vesper',.43),('Thorn',-.30),('Argent',.31)]):
    obj=bpy.data.objects[key]
    obj.location=((i-1)*1.72,0,-1.345)
    obj.rotation_euler.z=yaw
sc.camera.data.ortho_scale=5.28
sc.render.resolution_x=2640
sc.render.resolution_y=960
sc.render.filepath=str(Path(bpy.data.filepath).with_name('Detail.png'))
sc.cycles.samples=6
bpy.ops.render.render(write_still=True)
