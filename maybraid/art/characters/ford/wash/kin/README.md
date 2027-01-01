# Kin

[Kin atlas](atlas/README.md) adds the rest of the species catalog and a working Bevy preview.
Blender 4.3.2 · Cycles · 18 static character studies

[Compare the Braidman faces at the same angle](plates/study.png) · [Inspect the facial planes](plates/planes.png) · [Compare all twelve travelers at one scale](plates/travelers.png)

![Neri, Seren and Orr](plates/study.png)

The round cheeks stay with Neri. Seren has the highest cheek line, a long bridge and the narrowest chin. Orr has the widest jaw, a heavier upper lid and a lower brow. The nose and eye sockets belong to the head surface. Colored strokes follow that same surface in three dimensions.

| Portrait | Members, left to right | What changes |
| --- | --- | --- |
| [Braidman](plates/Braidman.png) | Neri, Seren, Orr | Jaw, cheekbones, nose, eyelids and hair |
| [Brokker](plates/Brokker.png) | Rail, Ibis, Kite | The neck sweeps into a straight, dipping or hooked bill. The crest balances its length. |
| [Wumbus](plates/Wumbus.png) | Rowan, Sedge, Old Moss | Brow, muzzle depth, ruff, ear height and chin |
| [Mygr](plates/Mygr.png) | Sorrel, Rush, Ash | Three lynx-like profiles with different ear spans, temple markings and cheek tufts |
| [Epiphant](plates/Epiphant-detail.png) · [Full bodies](plates/Epiphant.png) | Pebble, Willow, Basalt | Body weight, forehead, stance width, trunk gesture, fans and tusks |
| [Bikanwarda](plates/Bikanwarda-detail.png) · [Full bodies](plates/Bikanwarda.png) | First Rain, Frost, High Water | Three crown studies for the same elder encounter, displayed at portrait scale |

![An Epiphant without ears, eyes, ornaments, tusks or toe plates](plates/hide.png)

The neutral plate turns Pebble's bare skin through three angles. A smooth union blends the leg volumes into the shoulders and haunches before surface extraction. The trunk, head, torso and all four legs share a single closed mesh. The generator checks winding, connectivity, volume and edge use. A second test checks opposite edge pairs on the exported triangles, including across pigment boundaries.

## Inspect or remix

Each PNG in `plates` has a matching editable Blender scene in the download. Use F12 for the watercolor render. Each sitter has a parent empty. For a different composition, set the **Frame edge** shape keys to zero on cropped components and unhide any props. The full GLBs in `models` have no framing edits. They carry a lightweight vertex-color approximation of the wash.

Run from `ford/wash`. The composer uses stock Python. In a source checkout, generate the models with the Blender build command below first.

```sh
python kit.py kin/recipes/Braidman-1.json seren.glb --library kin/library
```

A recipe can combine Orr's face, Seren's hair, a windblown cape and a locally dyed hair color.

```json
{
  "fit": "Braidman",
  "palette": "ford",
  "swap": {
    "head": "Braidman.head.2",
    "hair": "Braidman.hair.1",
    "cape": "Braidman.cape.wind"
  },
  "local": {"hair": {"hair": "b96830"}}
}
```

Use `kin/library/catalog.json` for slot names and paint tokens. Each giant hide selects a matched gaze component containing facial marks, nostrils and toe plates. Omit the gaze override when exchanging hides. Ears, tusks and crowns can be exchanged independently within their fit. Other facial details stay attached to the matching head. Check new combinations in profile for intersections.

## Regenerate

```sh
blender -b --python-exit-code 1 -P kin/build.py
python -m unittest kin.test_kin
for view in study Braidman Brokker Wumbus Mygr Epiphant Bikanwarda Epiphant-detail Bikanwarda-detail
do
  blender -b --python-exit-code 1 -P kin/portrait.py -- "$view" --width 2520 --samples 6 --save
done
blender -b --python-exit-code 1 -P kin/portrait.py -- travelers --width 2250 --samples 5 --save
for view in planes hide
do
  blender -b --python-exit-code 1 -P kin/portrait.py -- "$view" --width 1914 --samples 24 --save
done
```

The four travelers reuse the earlier body poses and wardrobe. See the [game integration notes](atlas/README.md) for the live rigs and modular Braidman creator. The giant surface studies remain static.
