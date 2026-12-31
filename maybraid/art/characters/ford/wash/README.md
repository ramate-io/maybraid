# Thaw

[Kin](kin/README.md) expands the cast with 18 Blender studies, close-ups and neutral mesh comparisons.

[Open the mood board](board.html) · [Four travelers](proofs/lineup.png) · [Two giants](proofs/giants.png) · [Wardrobe test](proofs/variants.png)

All characters in these pictures have been exported as components, assembled by recipe, and imported into Blender for rendering. The landscape is made of overlapping cut shapes in the camera plane. The sky, shadows and marks on the paper are procedural. The six figures are three-dimensional. No reference image or character painting is embedded in the geometry.

| Scene | Palette and light | What to look for |
| --- | --- | --- |
| [The first note](proofs/snow.png) | Peach sky against blue-violet pines | The cool bands of the Bikanwarda's ears lead back to the surveyor's warm collar. |
| [A letter at noon](proofs/meadow.png) | Reed green, maize and lake blue | Compare the Brokker's narrow legs and fan of primaries with the Wumbus's wide apron. |
| [Last crossing](proofs/twilight.png) | Apricot and plum | The tail and trunk curve away from each other, clear of the sunset. |

## Try it

Open the bundled Thaw.html in a browser with WebGL 2. Drag to turn the figure. Change the clothing and clasp, click a pigment, then save a JSON recipe or a standalone GLB. Palette changes restore that palette's default colors. The viewer needs no service or connection. From the repository, run `python viewer.py` first to embed the library in the HTML template.

## Compose a character

Run these commands from the directory containing kit.py. Composition uses Python 3 and the standard library. Use the recipe next to any of the assembled GLBs as a starting point.

```sh
python kit.py proofs/assembled/variants-1-Braidman.json winter.glb
python -m unittest test_kit
```

```json
{
  "fit": "Braidman",
  "palette": "snow",
  "swap": {
    "cape": "Braidman.cape.wind",
    "clasp": "clasp.star"
  },
  "dyes": {"jade": "c47c52"},
  "local": {"cape": {"red": "c34a3c"}}
}
```

- [The catalog](library/catalog.json) lists the six fits, their default slots, 43 parts, the three palettes and the attachment transforms. An empty string removes an optional part. A new garment must fit the body it was cut for. The clasp socket is shared across all four travelers.
- Each model has one mesh node per part. Node extras keep the fit, slot and part identifier. Material extras keep the pigment token and six-digit sRGB value. Slot-local colors override shared dyes, which override the palette. A recolor leaves the geometry bytes untouched.
- The assembly origin is at ground level. GLBs use metres, +Y up and +Z forward. Blender uses +Z up and -Y forward. A clasp is authored at unit size and receives translation and scale when attached.
- The GLBs use indexed geometry, normals, a vertex tint and unlit materials. They retain a portable version of the painted shading. The offline viewer shades the surface using its normals. The full pigment wash, paper grain and environment live in the Blender scene. A generic glTF viewer will show a flatter result.
- These are static poses. They do not carry the previous acting study's pivots, an animation rig or gameplay sockets. The backdrop is composed for the saved camera. These are art-direction studies, with no changes to live gameplay or the equipment system.

## Rebuild from Blender

The shared shape functions live in [study.py](../study.py). Blender 4.3.2 was used here. The flake provides Blender on Linux and wraps the installed app on macOS. The scene builder runs in a new background process. Keep hand edits in separate files, since rebuilding replaces the generated output.

```sh
blender -b --python-exit-code 1 -P sculpt.py
for view in lineup snow meadow twilight giants variants
do
  blender -b --python-exit-code 1 -P wash.py -- "$view" --save --out proofs --width 2140 --samples 6
done
python viewer.py
```

The first command writes the component library. The render loop regenerates all the recipes, assemblies, PNGs and Blender scenes. It imports the same GLBs that ship in the bundle. To review individual parts, select their named nodes under the character in the Outliner, then use rendered shading or F12. Use the material color setting in solid mode for a quick silhouette review.

Validation covered the 43 individual parts, 15 assembled GLBs and a browser-exported variant with Khronos glTF Validator 2.0.0-dev.3.10. A second build from that browser recipe produced matching mesh bytes and glTF data in Python.
