# Laser trails

![Needle, Braid, Flame, Arc, Spectral and Filigree in the firing range](catalog.webp)

[Solid colors](solid.webp) · [Bright backdrop](bright.webp)

Watch the [multicolor catalog](catalog.mp4), [solid catalog](solid.mp4),
[Filigree palette comparison](filigree.mp4) and [Spectral sweep and release](sweep.mp4).

The [firing range example](../../maybraid/items/firing-range-playground/README.md#laser-trail-studies)
renders the same strips, shader and history as live firearms. The studio
controls the endpoints so each take repeats. The duel and world captures
use the live barrel pose and collision query. All videos are silent.

| Study | What to inspect |
| --- | --- |
| [Needle](needle.webp) | Narrow core and detached amber sparks |
| [Braid](braid.webp) | Three strands opening and closing around the bore |
| [Flame](flame.webp) | Asymmetric tongues and drifting embers |
| [Arc](arc.webp) | Angular branches and rebuilt forks |
| [Spectral](spectral.webp) | Translucent pink and violet wisps |
| [Filigree](filigree.webp) · [Solid gold](gold.webp) | Nested diamonds and traveling points of light |
| [Sweep](sweep.webp) | Older world-space strokes fading away from the moving tip |
| [Contact](contact.webp) | Scripted shield and floor endpoints |
| [Salvo](salvo.webp) | Twelve crossing beams |
| [First person](first.webp) | Near-camera readability |
| [Third person and NPC](third.webp) | Live duel and incoming fire |
| [Noon](noon.webp) and [dusk](dusk.webp) | Streamed terrain and vegetation |

## Reproduce the visual checks

Run from the workspace root with a Vulkan or Metal renderer. The commands
exercise Bevy's WESL compiler and the material pipeline. The Pillow check
samples each row during extension, sustain and release. It catches missing
draws, stationary beams, lingering cores and identical palette outputs.

```sh
cargo build -p firing-range-playground --example laser_trails
exe=target/debug/examples/laser_trails
"$exe" catalog --sequence multi
"$exe" catalog --palette solid --sequence mono
python3 profiling/laser-trails/verify.py multi mono
"$exe" close --family filigree --palette solid --sequence gold
"$exe" close --family filigree --palette multicolor --sequence jewel
ffmpeg -framerate 30 -i gold/%04d.png -framerate 30 -i jewel/%04d.png \
    -filter_complex "[0:v]crop=1280:410:0:155[a];[1:v]crop=1280:410:0:155[b];[a][b]vstack" \
    -c:v libx264 -crf 15 -pix_fmt yuv420p filigree.mp4
"$exe" sweep --family spectral --sequence sweep
"$exe" duel --family braid --npc arc --capture third.png --frame 22
"$exe" duel --family flame --npc spectral --first-person --capture first.png --frame 20
for family in needle braid flame arc spectral filigree
do
    "$exe" close --family "$family" --frame 25 --capture "$family.png"
done
"$exe" catalog --bright --frame 28 --capture bright.png
"$exe" contact --family flame --frame 29 --capture contact.png
"$exe" salvo --count 12 --frame 8 --capture salvo.png
cargo run -p maybraid-world-playground --features maybraid-world/debug-commands -- \
    --start-at=1746.8,1037.9 debug laser-trails world-stills --family filigree --settle 10
```

The catalog stills use frame 30, the sweep uses 18 and the Filigree stills
use 25. The videos use 90 consecutive frames at 30 fps. In the Filigree
comparison, the solid gold beam is on top and the multicolor beam is below.
Encode the multicolor catalog with
`ffmpeg -framerate 30 -i multi/%04d.png -c:v libx264 -crf 15 -pix_fmt yuv420p catalog.mp4`.

## Benchmark handoff for maybraid-gpu

Build once on the target GPU. Use the same driver, power mode, resolution,
camera, MSAA and presentation settings for all runs. Leave screenshot
readback off. The steady salvo keeps the camera fixed while increasing the number of crossing beams.

```sh
cargo build --release -p firing-range-playground --example laser_trails
target/release/examples/laser_trails salvo --width 1920 --count 1
target/release/examples/laser_trails salvo --width 1920 --count 16
target/release/examples/laser_trails sweep --width 1920 --family spectral
```

Allow 10 seconds for pipelines to settle, then record three 30-second samples
per case. Report the GPU model, revision, median and p95 frame time, transparent
pass time, draw count, vertex and fragment invocations and buffer uploads.
Use a GPU frame debugger to isolate the laser material. Compare the one-beam
and 16-beam deltas, then inspect peak overdraw at the crossing and during the
Spectral sweep. Repeat at half width to distinguish pixel cost from vertex
cost. In a close or first-person view, check whether the core and tip dominate
the transparent pass.

One shared indexed mesh supplies 1,076 triangles per beam. One shared material
reads a tightly packed buffer of 224 bytes per live or fading beam, including
four history samples. No new ray casts, per-mote entities or CPU mesh rebuilds
are involved. These counts describe the implementation. Software Vulkan
captures here provide visual evidence only.
