"""Render one half of a looping, three-quarter turn from a packed study scene."""
import bpy, json, math, sys
from pathlib import Path

studio = Path(bpy.data.filepath)
model_list = json.loads(studio.with_suffix('.json').read_text())
out = Path(sys.argv[sys.argv.index('--')+1]).resolve() / studio.stem
out.mkdir(parents=True,exist_ok=True)
scene = bpy.context.scene
scene.render.resolution_x = 1440
scene.render.resolution_y = 900
scene.render.use_persistent_data = True
scene.cycles.samples = 2
scene.use_nodes = False
items = [bpy.data.objects[Path(entry['asset']).stem] for entry in model_list]
for frame in range(37):
    angle = -math.cos(frame*math.pi/36)
    for root in items:
        root.rotation_euler.z = angle*(0.72 if studio.stem == 'wardrobe' else 0.82)
        if studio.stem == 'arsenal':
            root.rotation_euler.x = 0.20 - 0.15*angle
    scene.render.filepath = str(out/f'{frame:02}.png')
    bpy.ops.render.render(write_still=True)
