# Durham inspection and capture

`durham-playground` keeps the interactive commands and adds two startup commands.
All coordinates are world metres (Y up). Output directories contain the exact
options, world seed, sample or camera coordinates, and a deterministic checksum
for CPU maps. Capture startup applies the seed to base terrain, Jersey and
Marazion before the generation session starts.

## Regional and drainage overview (no GPU)

```sh
cargo run -p durham-playground -- overview \
  --seed 42 --center 20480 20480 --extent 40960 --pixels 768 \
  --drainage --output captures/seed42
```

This invokes the production `RegionalTerrain` evaluator, then optionally the
production `DrainageComplexCell::build_plan` and `BasinFeatureCell::realize`.
It samples their grading and indexed `HydroComplex` correction into a bounded
image. It never requests fine terrain cells or builds the full fine world grid.
A cropped view still plans from the full enclosing drainage allocation, so
zooming into a lake does not change its graph.

Outputs:

- `regional.ppm`: regional terrain, fixed height colors and slope hillshade.
- `transect.csv`: height, slope and independent character fields across the map center.
- `drainage-wet.ppm` / `drainage-dry.ppm`: identical generated bed, with and without water.
- `drainage-graph.svg`: downstream arrows, lake lobe allocations, hydraulic levels,
  candidate outlets (orange circles), and conservative feature support (dashed).
- `basin-points.csv` / `basin-reaches.csv`: stable IDs, coordinates, levels and areas.
- `island-streams.csv` contains ordered child stations, receiving lake ID,
  world position, water level, contributing area in m² and headwater pond flag.
- `settings.txt` / `drainage-settings.txt`: sample pitches, timings and checksums.

The image top is negative Z and right is positive X. PPM is lossless and can be
converted to PNG with `ffmpeg -i regional.ppm regional.png` or ImageMagick.
These are **coarse diagnostics**, not screenshots of gameplay or of the water
shader. They deliberately exclude Jersey leaves and pocket water. Features
narrower than the image sample pitch may disappear from the map.

`--legacy-base` exports the previous base-noise field. It is not the previous
complete terrain composition. Use an actual base-commit executable with the
same capture harness for an exact old/new rendered comparison.

Repeat with other seeds and negative coordinates. Identical sample checksums
must match; wall-clock timings are expected to vary. Setup and sample timings
are CPU diagnostic costs, not HCSG cold/warm, streaming, or GPU frame times.

### Comparing drainage systems at the same scale

The default planner groups 40.96 km regions into drainage systems 40.96,
81.92 or 163.84 km across. Within a system, low outlets from child regions
connect to a shared trunk before tributaries and lake levels are resolved.
Streams can cross child boundaries. Separate top-level systems drain
independently. The `owners` count in `drainage-settings.txt` tells you how
many complete systems were planned for the image.

Compare the same 163.84 km square across seeds. Seed 1 spans four systems,
42 has no regional lake here, 71 has an inland sea and 256 has a smaller lake.

```sh
for seed in 1 42 71 127 256; do
  cargo run -p durham-playground -- overview \
    --seed "$seed" --center 81920 81920 --extent 163840 --pixels 800 \
    --drainage --output "captures/systems-$seed"
done

cargo run -p durham-playground -- overview \
  --seed 71 --center 0 0 --extent 327680 --pixels 1152 \
  --drainage --output captures/surrounding-systems

cargo run -p durham-playground -- overview \
  --seed 71 --center 92160 110000 --extent 40960 --pixels 768 \
  --drainage --output captures/islands
```

The island survey uses the whole parent even when a view only covers a few
hundred metres. A pond and its stream share an ID. The last station is on the
receiving lake at its exact level. Island catchment areas are already included
in the parent and should be counted once. See the
[seed 71 views](../../../../../profiling/island-drainage/README.md) for a
matched overview and 3D capture.

## Reproducible rendered captures

```sh
cargo run -p durham-playground -- capture \
  --seed 42 --camera 0 1000 1600 --target 0 0 0 \
  --radius 4 --width 960 --height 540 --time 2 \
  --output captures/render-seed42
```

Camera and target are explicit absolute coordinates. `--radius` requests a
bounded square of fine terrain centered on the target, with no macro rings;
4 means 8×8 origin cells. This makes local captures practical on software GPUs.
`--cell-size 1280 --radius 6 --res2 5` covers a 15.36 km square in 144 cells
with nominal 40 m horizontal samples, useful for rendering a complete lake.
Terrain and water use the same changed origin layout and sample lattice.
`--mixed-lod` restores the playground bands for seam inspection; otherwise capture
uses uniform `--res2` resolution (5 by default). Regional views may lose narrow
channels at this coarse pitch. Use the CPU overview to find locations first.

`--no-water` hides only rendered water. Add `--water-debug 1` for displacement,
`2` for normals, `3` for foam, or `4` for velocity/turbulence. `--wind 0`,
`--flow 0`, and `--geometry 0` isolate individual components. The same shared
material and cached water meshes are used by regular gameplay.

```sh
cargo run -p durham-playground -- capture \
  --seed 42 --camera 0 1000 1600 --camera-end 400 850 1300 \
  --target 0 0 0 --radius 4 --frames 90 --fps 30 --time 2 \
  --output captures/route
ffmpeg -framerate 30 -i captures/route/frame-%05d.png \
  -c:v libx264 -pix_fmt yuv420p captures/route.mp4
```

The linear path and material time advance only between saved frames; asynchronous
readback does not change their sampling. Warmup runs in real time so generation and mesh fulfillment can progress.
The simulation clock resets to the authored phase when recording starts and
is frozen during readback. The manifest includes per-frame camera, time, mesh/vertex counts,
and elapsed wall time. Wall time includes readback and cannot be interpreted as
CPU/GPU frame time. Files are checked before a successful exit.

The harness waits at least `--warmup-seconds` (15 by default) and requires 60
frames with unchanged mesh count; this is a settling heuristic, not proof of
complete streaming. Increase warmup for difficult scenes and inspect the output.
`--timeout-seconds` bounds a failure to settle (180 by default). HUDs are hidden.

A display server is still required by the rendered capture command. A software
Vulkan driver plus Xvfb can be used, for example `xvfb-run -a ... capture ...`.
The overview command exits before constructing the Bevy app and needs no display
or GPU. Record driver/device information next to captured performance results.

For a real contact demonstration, add `--actor X Y Z --actor-end X Y Z` to
spawn an orange capsule whose center follows a linear path. Its actual water
column queries generate the events. `--actor-motion-frames 45 --frames 90`
shows movement followed by stopping and decay. Start above/dry and move into
water for an impact; start wet and move for wakes. The capsule is 1.8 m tall.
Keep per-frame travel under 16 m and time steps under 0.5 s to avoid the deliberate
teleport/gap reset. Camera motion remains independent of actor motion.
