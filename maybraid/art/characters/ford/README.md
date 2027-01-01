# Low water

See [Thaw](wash/README.md) for the watercolor study, interchangeable parts and recipe exporter. The original motion study is preserved below.

A surveyor measures the crossing, a courier tests the current, a potter carries tea, and a guard watches the far bank.

[Open the four characters in Blender](Low-water.blend) · [Watch the 3.5 second acting study](First-note.mp4) · [View the full lineup](lineup.png)

![The four travelers at a common scale](lineup.png)

## The first note

Scrub frames 1–84 at 24 fps. Imagine a low call from upstream. At frame 4 the Mygr's ears start to turn. Watch the Brokker catch its balance, then follow the Braidman's braid past the turn of the head. The Wumbus takes the longest to look up. The tea stays level. The clip is silent.

The little green ring is fired clay. Look for it on four different fastenings.

| Portrait | Shape to keep at a distance | Construction |
| --- | --- | --- |
| [Braidman](Braidman.png) | A loop above a red triangle beside a vertical staff | Three strands turn around the same swept curve. The rain cape, coat, girdle and breeches each have their own hem. |
| [Brokker](Brokker.png) | One high foot, two long wings, a bill that balances the crest | Four ranks of feathers overlap. The strap passes under the feathers and the letter sits behind the lip of a curved pouch. |
| [Wumbus](Wumbus.png) | An arch of dark fur over a bell of yellow | The diamond stitches and minnows follow the apron. Two large paws make the cup look fragile. |
| [Mygr](Mygr.png) | An alert ear and a high tail above folded legs | The split coat clears the heels. A short receiver keeps the forearm visible under the barrel. |

## Two encounters

[Epiphant scene](Epiphant.blend) · [Full render](Epiphant.png)

![An Epiphant raises its striped trunk to the surveyor](Epiphant.png)

A rolled ear opens around a warm inner plane. Two bands above each foot echo the markings on the trunk.

[Bikanwarda scene](Bikanwarda.blend) · [Full render](Bikanwarda.png)

![Bikanwarda with a branching gold crown](Bikanwarda.png)

The elder has a darker hide and branching gold above its eyes. Small pale marks gather around the ears. The surveyor is scaled down in this composition to judge the encounter from a distance. The two encounter scenes are independent scale studies.

## Editing the scenes

The top-level character collections hold separate named meshes. Select the **Listen** pivots for the head turns. The braid, ear tufts, wings and tail have their own secondary keys. Use the material colors in solid view to judge shapes quickly. Render with Cycles to see the warm light, color variation and polished clay.

These are posed Blender models with local animation controls. Garments are modeled surfaces with their own folds and color bands. They have no cloth solver, game skeleton, equipment sockets or collision bodies. The guard's grip and the wing folds need another fit check once a movement rig exists.

## Rebuild

Run from this directory in the project's development shell. The flake provides Blender on Linux and an app wrapper on macOS. The scenes were built with Blender 4.3.2. Use a fresh output directory when preserving hand edits. The script builds a new scene in a background Blender process and writes to `ford-renders` by default.

```sh
blender -b --python-exit-code 1 --python study.py -- --save --width 2400 --samples 36
for name in Braidman Brokker Wumbus Mygr
do
    blender -b --python-exit-code 1 --python study.py -- --view "$name" --portrait --width 760 --samples 14
done
for name in Epiphant Bikanwarda
do
    blender -b --python-exit-code 1 --python study.py -- --view "$name" --width 1480 --samples 16 --save
done
blender -b --python-exit-code 1 --python study.py -- --width 1100 --samples 4 --movie
ffmpeg -framerate 24 -i ford-renders/take-%04d.png -vf hqdn3d=2:1.5:3:2 -c:v libx264 -crf 16 -pix_fmt yuv420p -movflags +faststart ford-renders/First-note.mp4
```

Use `--scene-only` to save an editable scene without rendering, `--frame 35` for the group reaction, or `--view Mygr --angle 45` for a side study.
