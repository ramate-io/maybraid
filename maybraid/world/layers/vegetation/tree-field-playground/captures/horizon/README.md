# Discovery from the ground to the outer terrain ring

These are game captures with GPU vegetation, Sharp rendering and proxy canopy
shadows. The origin is on a steep hillside. The compass views use the free
camera at (0, 420, 0) looking down 0.26 radians. A higher sweep at
(0, 1050, 0) looks down 0.51 radians to see past the hillside.
Terrain streams out to 3.84 km on each axis around the snapped viewer.
An intervening mountain can hide the outer ring.

## Replay

Use a fresh save and output directory per run. Start from this directory
to resolve the scripts. Set MAYBRAID_ASSETS and MAYBRAID_BIN to absolute paths.

```sh
here="$PWD"
export MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_EXPERIMENT_TREE_FIELD=gpu
export MAYBRAID_VISUAL_STYLE=sharp MAYBRAID_VSYNC=off
unset MAYBRAID_SKIP_CAMERA_DRAWS
capture_grove() (
  cd "$(mktemp -d)" || exit 1
  echo "$PWD"
  MAYBRAID_RESOLUTION="$1" MAYBRAID_SHADOWS="$2" MAYBRAID_SAVES="$PWD/saves" \
    "$MAYBRAID_BIN" --start-at="$3" --agent-script "$here/$4.jsonl" \
      --agent-diagnostics --agent-exclusive --agent-quit --agent-events "$PWD/events.jsonl"
)
capture_grove 800x450 low 0,0 origin
capture_grove 960x540 high 1746.8,1037.9 forest
```

The capture binary used software Vulkan, shadow counters and an 80 ms
scene spawn budget. The final sweep suspended the 3D camera for part of
warmup while the terrain streamed. The script approximates this with a
56 second wait facing the sky. Compare poses after checking the surfaces
have arrived. Wind, NPCs and terrain readiness can differ between runs.
The scripts set diagnostic health for the camera pass. Use the unmodified
release binary for timing.

## Why the horizon changed

Grove tiles retire on a square grid. Tree selection tests the 3D distance
from the camera to a root. A square cutout in the overlay left the corners
of that grid exposed. The difference is particularly visible on hillsides.
The new overlay fades in over the last 200 m of the 1 km tree range. It
uses the terrain position before displacing the canopy. Triangles entirely
inside 800 m clip before rasterization. Terrain skirts are excluded.

The three terrain pitches own disjoint areas for the canopy, including
the near disk where terrain can be far below an elevated viewer. The layout
test checks 528 candidate cells across all 2,304 fine-grid footprints.
These counts describe the lattice before biome selection and culling.
At the origin, the storage logs reported 256 near, 192 far and 80 background
cells, compared with 4,048 fine and 256 medium records on
[#1725](https://github.com/ramate-io/maybraid/pull/1725). These are storage
counts. A record can be empty or outside the view.

## What to compare

- Compare [the square transition](square-north.png) to [the radial
  transition](last-north.png) at the same north camera. The forest and
  early east shots predate this change and the terrain collider priority
  change. The early east shot documents an arrival problem. The radial
  view fills the foreground but a straight boundary remains on the upper
  north ridge. Steep slopes still show streaks and individual speckles.
- At the origin, compare the early east view with the later compass sweep.
  Look for open ground under trees, streaks on skirts, floating crowns
  and repetition at transitions between terrain pitches.
- In [Area 1746](../area-1746/painted/README.md), compare the nearest
  fork, the shape of the sunlit crown edges and the ground in shade.
- Low shadows now taper from 86.4 to 120 m and High from 216 to 300 m on
  vegetation. Ground shading estimates the missing diffuse contribution
  over the same interval. Beyond the last cascade, distant canopy uses
  painted relief and fog without casting kilometre-scale shadows.

## Descriptor counts before camera selection

Compared with [#1725](https://github.com/ramate-io/maybraid/pull/1725), using
the first matching inventory at each numbered generation in the
initial capture pass, before the radial fade and collider ordering changes.
The final origin pass reproduced those counts. Neither revision logged
truncation at these points.

| Location | Generation | Groves | Plants | Wood before | Wood after | Foliage before | Foliage after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Origin | 1272 | 1,142 | 20,227 | 142,811 | 40,937 | 111,390 | 86,803 |
| Area 1746 | 1523 | 1,387 | 64,264 | 436,366 | 127,326 | 303,140 | 165,953 |

These are resident records before culling. They do not measure draw calls,
shaded pixels, update times or the frame interval. The common vertex
template still reserves slots for larger leaf types. Broadleaf crowns
return early for unused slots.
