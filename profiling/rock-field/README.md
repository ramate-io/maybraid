# Rock field review

[See the current formation and grass pass](variety/README.md) on #1732,
which includes the shoreline work and targets the shared-depth renderer
in #1641. The capture procedures and measurements below describe the
earlier prototypes.

## Original checkpoints

The game code was on two opt-in drafts. The forest checkpoint is #1731
(`d19788327f623daa95f65adf05769d106b79a557`). The separate shoreline
checkpoint is #1722 (`a2b3415fa425a43d9c6b9fb3d20978a1907a9c97`).
The patch renderer is #1732 (`b719dee5fab40b7c805c38a08e66b06782398f1b`).
The gameplay changes are #1733 (`a9d96ee4dd08e39d0d0e04f3661843001ceea1a6`).

## Run in Discovery

```sh
MAYBRAID_EXPERIMENT_TREE_FIELD=gpu MAYBRAID_ROCKS=on cargo run -p maybraid --bin maybraid
```

Enter Discovery. Restart with `off` for forests alone or `debug` for patch
bounds, owner colors and blue chip highlights. This is a startup setting
because it also participates in terrain composition. Omit diagnostics for
timing. Unset `MAYBRAID_ROCK_SHORE` for natural sectors.

## Matched views

The captures use Durham playground with the actual GPU tree presenter, a
repeatable young storybook forest fixture and the #1722 terrain sources.
They isolate the rock changes from Discovery streaming, grass, NPCs and
other grove layers. This leaves in-game root intersections and grass
clearance unverified. Pairs use the same tree count and camera. Images are
960 × 540. The travel clips are 640 × 360 at eight authored frames per second.

| Scene | Seed | Forests | Forests + rocks |
| --- | --- | --- | --- |
| Forest fracture | 42 | [off](grove-off.jpg) | [on](grove-on.jpg) |
| Rocky riverbank | 42 | [off](rough-off.jpg) | [on](rough-on.jpg) |
| Quiet riverbank | 71 | [off](quiet-off.jpg) | [on](quiet-on.jpg) |
| Gradual lake beach | 71 | [off](beach-off.jpg) | [on](beach-on.jpg) |
| Cliff-backed inlet | 1 | [off](inlet-off.jpg) | [on](inlet-on.jpg) |
| Forced headland | 71 | [off](headland-off.jpg) | [on](headland-on.jpg) |
| Forced reef | 71 | [off](reef-off.jpg) | [on](reef-on.jpg) |
| Forced crossing from above | 71 | [off](plan-off.jpg) | [on](plan-on.jpg) |
| Forced crossing at eye height above the lake | 71 | [off](eye-off.jpg) | [on](eye-on.jpg) |
| Fast approach | 42 | [off](forest.mp4) | [on](crossing.mp4) |

The first five rows use natural rock placements. The forest fracture and
riverbank views use the first draft. The beach and inlet use the corrected
dry-ground rule in the second draft. The controlled survey selects a
station at XZ (100252, 85736) and direction (0.8, 0.6), with a tree
clearance zone in both survey arms. It still uses the actual lake level,
terrain lift, support checks and patch ownership. Automatic lake sectors
use the ellipse and an outlet exclusion test. Their visual coverage needs
a larger seed survey.

## Reproduce the disposable integration

Start on the second draft with a new absolute directory for the review.
The script restores only the required terrain, water and mesh sources
at the pinned SHA, then applies the small harness patch. The patch adds a
local 1.25 m refinement target along the coast to the newer sampling API.
The original forest branch lacks that API. The existing extractor and
volumetric fallback remain in place. Neither source branch is modified.

```sh
cargo test -p terrain-rock-field --lib
cargo test -p durham --lib
cargo build -p maybraid-world --lib
profiling/rock-field/combined.sh "$PWD/../rock-review"
cd ../rock-review
cargo test -p terrain-watersheds --lib --test joined_hydrology
cargo build -p durham-playground --bin durham-playground
for scene in grove rough quiet beach inlet headland reef plan eye walk trip; do
    for mode in off on; do
        profiling/rock-field/capture.sh "$scene" "$mode" "$PWD/$scene-$mode" >"$scene-$mode.log" 2>&1
    done
done
python3 profiling/rock-field/verify.py reef-off.log reef-on.log > survey.csv
python3 profiling/rock-field/measure.py walk-off.log walk-on.log > walking.csv
python3 profiling/rock-field/measure.py trip-off.log trip-on.log > approach.csv
ffmpeg -framerate 8 -i trip-on/frame-%05d.png -pix_fmt yuv420p -c:v libx264 -crf 17 crossing.mp4
```

[Camera arguments](capture.sh) include the seed 42, 71 and 1 shoreline
views. The replay runs the final gameplay draft for every view. The
shoreline checks now wait for the water entry before recording a column.
Tree sampling and worker completion order can still affect setup.
The replay allows 16 stable frames for pipeline warmup. An initial overhead
baseline showed a tree shadow before the foliage rendered. Repeating the
capture produced a complete canopy and the identical grid.

## Checks

The forest-based stack passed all seven rock tests and 60 Durham tests.
Durham skipped its ignored microbenchmark. The isolated shoreline checkout
passed 151 watershed tests and 15 joined hydrology tests, including lake
connectivity and downstream flow. Those suites exercise the hydro model.
The separate shoreline grid below covers the new height operation.
The rock and coast checks also ran against the combined dependencies.

## Water and collision

[The raw grid](water.csv) samples one-metre steps along the straight
survey axis from −32 through 60 and across from −10 through 10. The reef
and overhead camera pairs returned identical grids. Resting elevation
remained −561.99207 m. 1,121 beds rose and none fell. The number of wet
columns fell from 1,526 to 1,084. Early headland and eye-height baselines
had incomplete water publication and were excluded from these counts.

All 315 samples at stations 20 through 34 were identical, including 271
wet samples. The shallowest wet edge was 0.053 m deep. Across offsets +1
through +10 the continuous sampled lane retained at least 3.057 m water
depth across 9 m. This is sampled bed clearance. Hull clearance between
finite overhangs still needs gameplay review.

The actor test removes the visual patch and turns the viewer away 1.4 km
from the actor. It compares the retained compound ray hit to the reloaded
distant record by feature ID and distance. The collision boxes deliberately
approximate the angular shoulders. Distant queries only cover loaded areas.

## Software measurements

[Per-scene results](results.csv) and [all five-view travel samples](travel.csv)
were collected on Mesa llvmpipe with a debug build, concurrent workloads and
asynchronous count diagnostics. There is no hardware GPU time or meaningful
FPS comparison. Counts come from the indirect argument buffers. Draw counts
are the ready-path submission budget for one camera and four cascades.
They include zero-instance calls. Buffer sizes exclude allocation overhead,
the renderer's global resources and the 4-byte diagnostic copies per view.
CPU preparation includes render queue writes, excludes worker generation
and simulation, and is sensitive to software rendering backpressure.

Both approaches use 128 tree roots. The authored 85 m flight crosses the
96 m X and Z patch boundaries between frames 13 and 14, moving from a
distant silhouette into close chip detail. It runs at about 30 m/s in
scene time. Capture wall time includes readback and software rendering.

| Added rock work | Off | On |
| --- | ---: | ---: |
| Last owner count | 0 | 81 |
| Last structural blocks | 0 | 307 |
| Camera-selected instances | 0 | 29–66 |
| Indirect draws per ready frame | 0 | 5 |
| Logical GPU bytes | 0 | 1,229,492 |
| Upload with unchanged slots | 0 | 560 B |
| Largest observed five-view upload | 0 | 52,852 B |

The 115 unchanged-slot samples had median preparation of 1.086 ms.
The 13 changing-slot samples had median preparation of 1.781 ms. Those
samples include initial admission and the switch from target to camera
focus as well as travel. They measure stability and turnover within one
short flight.

A separate [walking-speed pair](walking.csv) follows a 5 m line at 1.43 m/s
within one owner, sampled at 2 Hz. All eight recorded poses and 128 tree
roots matched. The rock camera selected 70–73 instances. The 44 samples
with unchanged slots each uploaded 560 bytes, with median preparation
of 0.8125 ms. Samples during admission are included separately in the CSV.
Sustained gameplay and GPU timestamps on hardware remain outstanding.

## Art direction

Keep sparse placement and the clear bank stretches. Improve each landmark
by breaking up the regular crest spacing, varying the exposed shoulders and
burying the smaller side chips more consistently. The survey exposes a
terrain crack pattern and repeated bright water streaks visible with rocks
off. Check shoreline aliasing, root and grass clearance, and the box-to-face
gap from an actual Discovery player before enabling the feature by default.
