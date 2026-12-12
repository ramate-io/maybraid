# First presentation iteration: published PR1699

This historical review covers commit `f81543b23` (`durham-water-3`), before the programmable-swell refinement. Its references to unchanged vertex geometry apply only to that presentation iteration. See [the current visual review](visual-review.md) for the later four-control evidence.

That renderer gives the lake a clearer turquoise-to-deep-blue transition, suppresses the deep bed grid, and replaces broad periodic foam bands with thinner broken streaks. Shallow terrain remains visible. The steep flowing reach also shows broken, current-aligned whitecaps. The presentation remains stylized: reflections use the analytic sky/sun, and some regular wave/streak repetition is still visible.

## Matched grazing view

| PR1698 baseline | Refined water |
|---|---|
| ![Before grazing](evidence/before-grazing-frame-00000.png) | ![After grazing](evidence/after-grazing-frame-00000.png) |

The bed grid visible near the lower edge is strongly suppressed, and reflected wave bands read more clearly. Terrain and mesh geometry are unchanged between these water-branch views: 69 meshes and 426,109 vertices in each capture. This image does not demonstrate scene-object reflections.

## Shallow and deep controls

| Control | PR1698 baseline | Refined water |
|---|---|---|
| Approximately 1.46m deep | ![Before shallow](evidence/before-water-shallow-still-frame-00000.png) | ![After shallow](evidence/after-shallow-still-frame-00000.png) |
| Approximately 12m deep | ![Before deep](evidence/before-deep-still-frame-00000.png) | ![After deep](evidence/after-deep-still-frame-00000.png) |

These overhead controls disable wind, flow and geometric displacement. The final deep view no longer carries the bed tiles; the shallow view retains their detail. The broad sun reflection remains, while unwanted decorative ribbons in the calm-water control are absent.

The baseline [wind0/flow0 grazing image](evidence/before-grid-still-frame-00000.png) retained the grid, whereas the [encoded normal diagnostic](evidence/before-grid-normals-frame-00000.png) showed smooth bands. Those controls identified refracted terrain relief as the main grid source, rather than normal detail alone.

## Shelf and flowing-water foam

| View | PR1698 baseline | Refined water |
|---|---|---|
| Shallow shelf beauty | ![Before shelf](evidence/before-shelf-frame-00000.png) | ![After shelf](evidence/after-shelf-frame-00000.png) |
| Shelf foam mask (debug3) | ![Before shelf foam](evidence/before-water-shelf-foam-frame-00000.png) | ![After shelf foam](evidence/after-shelf-foam-frame-00000.png) |
| Flowing reach beauty | ![Before flowing](evidence/before-flowing-frame-00000.png) | ![After flowing](evidence/after-flowing-frame-00000.png) |
| Flowing foam mask (debug3) | ![Before flowing foam](evidence/before-flowing-foam-frame-00000.png) | ![After flowing foam](evidence/after-flowing-foam-frame-00000.png) |

The shelf mask changes from thick, nearly continuous periodic stripes to scattered elongated patches. The flowing reach uses wind0/flow1 and a generated resting grade of 0.2822; its full surface slope can activate foam. Its whitecaps are thinner and broken, but remain visibly stylized. The actual target bed is 588.643m beneath a resting surface of 596.642m, approximately 8m of depth. Both flowing captures have 25 meshes and 174,348 vertices.

## Short motion capture

| PR1698 baseline | Refined water |
|---|---|
| ![Before motion](evidence/before-water-motion.gif) | ![After motion](evidence/after-water-motion.gif) |

[Baseline MP4](evidence/before-water-motion.mp4) · [Refined MP4](evidence/after-water-motion.mp4)

Both clips contain 30 frames at 15 authored frames per second, covering shader time 2.000–3.933s at 640×360 with a fixed shelf camera. The final clip shows gentle wave, reflection and foam motion. Frames 0, 15 and 29 were inspected; all 29 adjacent-frame image differences were nonzero and of similar magnitude, without a sampled abrupt visual jump. This short clip does not establish long-duration continuity across arbitrary current bends or moving-camera LOD transitions. The 15fps encoding is not a measured renderer frame rate.

## Reproduction and provenance

All captures use seed 42, shader time 2 for stills, shared 160m terrain/water cells and res2=5 (nominal 5m spacing). Radius 2 gives 16 terrain cells at 640×360; the grazing pair uses radius 3 and 960×540. Each image has adjacent `settings.txt` containing the complete command line and `scene-diagnostics.txt` containing actual camera transforms, terrain heights and mesh bounds.

| Scene | Camera XYZ | Target XYZ | Controls |
|---|---|---|---|
| Grazing | `(14743,-346.7,26600)` | `(14743,-348.56,26800)` | wind1, flow1 |
| Shelf / motion | `(14743,-332,26830)` | `(14743,-348.56,26775)` | wind1, flow1 |
| Deep overhead | `(14743,-332,26600)` | `(14743,-348.56,26600.01)` | wind0, flow0, geometry0 |
| Shallow overhead | `(14743,-332,26830)` | `(14743,-348.56,26830.01)` | wind0, flow0, geometry0 |
| Flowing reach | `(13773.631,659.8641,16968.535)` | `(13853.73,596.6423,16905.416)` | wind0, flow1 |

The 0.01m overhead target offset avoids a degenerate vertical look direction. The flowing scene is selected from the production drainage graph, reach key 556951632091024898, with 53.47m channel half-width. It is not a hand-built test surface.

Baseline source is PR1698 at `dd4dbea92658e8d18fafba55a31edd3d0c3ae744`; the grazing baseline is reused from that PR's evidence. The presentation candidate is commit `f81543b23`, captured from the frozen `durham-water-3` executable. Earlier candidate images are excluded from the final comparisons.

| Executable | SHA-256 |
|---|---|
| `durham-baseline` | `a7c83daeb5636728ee70bc5088011e9dfb18cf4db2173bc98bb7ba61db9cff33` |
| `durham-water-3` | `95a179505ba885a6dd0d96392c087f9eb90b209f09b9b47b3aa7518498c64d1d` |

Raw frames remain under `/workspace/scratch/refinement`; only selected stills, three motion samples, compressed clips and settings are checked in. The renderer reused the existing terrain/water mesh cache because this branch changes water shading, not terrain geometry. Capture waits for a stable positive terrain mesh count; this is a settling heuristic, not proof of complete streaming.

Rendering used Vulkan llvmpipe LLVM19 under Xvfb77 on the shared Linux workspace. These are software-renderer observations; no hardware frame-rate or performance claim is made. Vertex-wave geometry itself is unchanged by this refinement; the earlier [actual displacement controls](../regional-water/visual-review.md) remain the geometric-wave evidence, while this report evaluates the revised presentation.
