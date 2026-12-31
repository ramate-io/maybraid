# Regional terrain and water: visual evidence

[View all archived captures](https://github.com/ramate-io/maybraid/tree/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence)

These images come from actual production evaluators and the Durham renderer.
The rendered captures use Vulkan llvmpipe software rendering on an AMD EPYC 9V74
VM exposing 5 CPUs, an unoptimized development build, and a 960×540 window.
They establish that the generated scene and shader render; they do not establish
performance on a physical GPU or an 8 GB unified-memory machine.

## Regional diagnostics

The 40.96 km maps sample the production regional field and basin realization at
768×768 (53.4 m spacing), with no fine world grid. They exclude Jersey leaves and
pocket waters; they are not screenshots of the terrain or water material.
The graph shows directed reaches, resting levels, planned lake lobes and effect
bounds. Its ellipses describe authoring support, not the final wet shoreline.

| Seed | Regional field | Realized drainage | Graph |
| --- | --- | --- | --- |
| 42 | [map](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/seed42-regional.png) | [wet](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/seed42-drainage-wet.png), [dry](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/seed42-drainage-dry.png) | [graph](evidence/seed42-drainage-graph.svg) |
| 71 | [map](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/seed71-regional.png) | [wet](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/seed71-drainage-wet.png), [dry](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/seed71-drainage-dry.png) | [graph](evidence/seed71-drainage-graph.svg) |

[Seed 42 regional drainage](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/seed42-drainage-wet.png)

Visual iteration replaced the first circular plateau edge with irregular margins
and replaced repeated round islands with a shared residual ridge. The current
maps show a long range, quiet plain, plateau, connected tributaries and lake bays.
The allocation-scale route organization and authored bowl shapes remain visible.
Natural drainage morphology still needs further artistic iteration.

## Matched original and revised terrain

[Original terrain at the identical lake camera](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/lake-before-frame-00000.png)

The original scene has scattered pocket lakes and local terrain variation. The
revised scene below has a connected, multi-bay regional lake and a long mountain
front. The same seed, world coordinates, camera, sample lattice and rendering
resolution were used. This is a genuine base-commit comparison, not the optional
legacy-base diagnostic. It compares the complete generation/rendering pipeline;
it does not isolate a material-only change at an unchanged water body.

## Rendered lake with water enabled and hidden

Both views use seed 42, camera `(14743, 8000, 32500)`, target
`(14743, -348, 25824)`, time 2 s, and 144 origin cells with 1280 m edges.
Terrain and water share `res2=4` (nominal 80 m horizontal pitch).
This covers 15.36 km without generating a fine terrain grid over the whole lake.
The published terrain height at the target is −403.56 m; the planned mean water
surface is approximately −348.56 m.

[Rendered lake, water enabled](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/lake-wet-frame-00000.png)

[Same rendered lake, water hidden](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/lake-dry-frame-00000.png)

The connected bays, peninsula and surviving ridge are readable in the actual
render. With water hidden, the graded bed and broad valley remain visible.
The coarse terrain shows faceted walls and abrupt shore slopes. The outer
square request boundary is visible at the image edges. These are inspection
captures, not evidence that coarse-grid shoreline quality is finished.

Exact flags and per-frame mesh/vertex counts are recorded in the accompanying
`*-settings.txt`; `*-scene-diagnostics.txt` records the camera quaternion,
published ground samples, mesh bounds and visibility. The capture waits for
real-time warmup and a stable positive terrain-mesh count, then resets the
simulation clock to the requested phase. Stability is a heuristic; these lake
views contain all 144 requested terrain meshes.

## Reproduction

```sh
cargo run -p durham-playground -- overview \
  --seed 42 --center 20480 20480 --extent 40960 --pixels 768 \
  --drainage --output captures/overview42
cargo run -p durham-playground -- capture \
  --seed 42 --camera 14743 8000 32500 --target 14743 -348 25824 \
  --cell-size 1280 --radius 6 --res2 4 --width 960 --height 540 \
  --time 2 --warmup-seconds 10 --timeout-seconds 240 \
  --output captures/lake-wet
# Repeat with --no-water and a different output directory for the dry pair.
```

The baseline renderer is built from commit
`c2aea377c` with only the same capture harness, seeded startup and missing
standalone HCSG session-seeder wiring repaired. Its terrain and water algorithms
are unchanged. The new renderer was copied before the baseline build to avoid
accidentally capturing the wrong shared-target executable.

## Player-height water inspection

[Grazing view from 1.86 m above the mean water surface](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/water-grazing-frame-00000.png)

The camera is `(14743, -346.7, 26600)`, looking toward
`(14743, -348.56, 26800)`. Published terrain is −360.54 m at the camera and
−350.80 m at the target, so the view spans approximately 12 m deep water to a
2.24 m shelf. This is a fixed free camera above water, not proof of walking or
swimming physics. The view uses 36 origin cells, 160 m edges and `res2=5`.

The water has visible broad bands and a calmer shallow margin. A grid-like
refracted/caustic pattern remains visible at the bottom of the view; sparse foam
and geometric silhouette motion are not strongly established by this still.
Those aesthetic requirements remain open rather than being inferred from shader
compilation.

## Scripted wake and decay, with event telemetry

[Actual four-second wake sequence](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/water-wake.gif)

[MP4 version](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/water-wake.mp4) · [per-frame telemetry](evidence/water-wake-interaction-stats.txt) · [summary](evidence/water-wake-summary.json)

This corrected capture uses code commit
[56dc3e023](https://github.com/ramate-io/maybraid/commit/56dc3e023eb150dbab176d455562398a140d7c10).
An opt-in capsule moves eight metres across actual published water over 20
sampled frames, then stops. The capture contains 60 frames at 15 fps. Wind and
visual current are disabled to isolate contacts; the camera stays fixed.
The scripted center is `(14739, -348.3, 25824)` to `(14747, -348.3, 25824)`;
the actual query reports surface −348.56165 m and approximately 55 m clearance.

The rendered trail is subtle but visible and spreads after movement stops.
Telemetry records 11 `Wake` events, zero drops, at most 11 active records,
a constant 1552-byte shared upload, and zero active records at the final frame.
Mesh/vertex counts stay at 34 / 198816 throughout. This establishes this contact
path and expiry, not a complete player swimming/landing acceptance matrix.

A significant performance gap remains: emitting frames used 547 contact/mask
queries and 43.4–63.1 ms in the interaction system; non-emitting sampled frames
used 0.58–1.44 ms. These are development-build measurements during software
rendering, not optimized physical-GPU results. The bounded wet-barrier mask
needs profiling/optimization before claiming a real-time frame budget.

## Actual geometric waves and warm-cache displacement control

[Two-second geometric wave sequence](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/water-waves.gif)

[MP4 version](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/water-waves.mp4)

The low inspection camera is 0.55 m above the mean water surface and looks
against the wind: `(14780, -348.01, 26600)` toward
`(14591.23, -348.01, 26533.93)`. The 30-frame, 15 fps sequence samples time
189–190.933 s, with wind enabled and current disabled. This is intentionally a
waterline inspection view, distinct from the 1.86 m player-height still above.

The visible silhouette rises by approximately one pixel at 640×360: the first
non-sky row changes from 178 to 177. Motion is gentle because the primary
360 m wave at 7 m/s has a roughly 51 s period. The clip does not establish a
strong, finished rolling-wave aesthetic or convincing whitecaps.

The following matched controls use time 190.25 s and water debug mode 1. This
mode derives grayscale from **interpolated displaced world height minus resting
world height** (`0.5 + 0.3 * displacement`), not from the normal map.

[Geometric displacement enabled](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/wave-displacement-on-frame-00000.png)

[Identical camera and time, geometric displacement disabled](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/evidence/wave-displacement-off-frame-00000.png)

Both controls use the same cached mesh and differ only in the geometry
multiplier. They run code commit
[fd17146a3](https://github.com/ramate-io/maybraid/commit/fd17146a371570a2166a09e2a25dd11b92bc402a)
and reuse the pre-existing disk-cache payloads. Normal detail remains configured;
the displacement debug output separates it from actual vertex movement. In the
water-only lower image region, the disabled control is uniformly RGB 187; the
enabled control spans RGB 207–209. The visible silhouette moves from rows 180–181
to row 177, a 3–4 pixel geometric difference. See the [pixel summary](evidence/wave-displacement-summary.json).

## Cost observations

These unoptimized software-renderer runs include cold setup, terrain generation,
shader warmup, settling and screenshot readback. They are **not CPU/GPU frame-time
measurements** and were not repeated as a controlled benchmark.

| Capture | Wall time | Process peak RSS | Terrain meshes |
| --- | ---: | ---: | ---: |
| Original lake camera | 100.81 s | 1038.5 MiB | 144 |
| Revised lake, water enabled | 113.73 s | 895.9 MiB | 144 |
| Revised lake, water hidden | 71.78 s | 880.7 MiB | 144 |
| Revised grazing water | 127.19 s | 736.5 MiB | 36 |
| Corrected wake sequence, 60 frames | 82.07 s | 668.5 MiB | 16 |

The final 768² CPU drainage maps cost 146.8 ms setup + 7114.3 ms sampling for
seed 42 and 215.2 ms + 8475.5 ms for seed 71. These run without a renderer or fine
terrain grid. The exact diagnostic scope and checksums are in the map manifests.

## Remaining visual acceptance gaps

- Discovery was not visually captured in this environment.
- Physical-GPU frame time, streaming memory budgets, and 8 GB unified-memory
  behavior are unverified by these software-renderer captures.
- Mixed-LOD water seams, mid-wave eviction/reload, foreground refraction
  discontinuities, and current advection through bends/confluences need dedicated
  moving views. Warm process reload is covered by the displacement pair, but
  moving-cell eviction is a distinct check.
- Complete player walking/landing/swimming/collision behavior is not established
  by a scripted inspection capsule.
- The current regional allocation pattern, coarse shore faceting, water grid
  pattern, subtle foam and subtle geometric wave silhouette need more iteration.


## Capture-discovered integration regression

The first scripted contact sequence showed no legible wake. Comparing frames
19→39 found only four pixels changing by more than 2/255; frames 39→59 had none.
Inspection found that the playground's private `WorldBaseTerrain` resource was
a distinct Rust type from the resource required by `DurhamSurface`, so the
optional contact-query parameter was absent. The playground now reexports the
Durham resource, with a regression checking reader availability. Per-capture
contact telemetry was added after the interaction system so subsequent evidence
can distinguish missing events, upload problems and insufficient visual strength.
The original no-contact sequence is not presented as a successful wake demo.


## Warm reload verification

A repeated run of the same water view exposed a disk-cache regression: cached
water meshes lost their custom `WaterRest` vertex attribute and the renderer
rejected them. The diagnostic screenshots from those failed runs are excluded
from positive visual evidence. The first cold wave sequence rendered correctly;
the decoder now registers the declared custom attributes and validates them.
The matched displacement controls successfully render against those same cached
payloads without clearing the cache, validating the warm process reload fix.
