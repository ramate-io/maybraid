# Published PR1700: first world refinement

This historical review covers commit `2a134e1095f48d55e90479b02fd2bb7415a819b8` (`durham-world-3`), before the follow-up review of ridge detail, lake depth and river shape. See [the current visual review](visual-review.md) for the later comparisons.

Those views remove the extreme needle-like crest walls seen in the baseline and show a broader sloped plateau approach. The lake is again one large connected basin, without the repeated rounded lobes or squared radial arms. Its overall oval/bean shape, several long straight river reaches, and the busy terrain material remain visible limitations; these images do not establish natural erosion or eliminate every local artifact.

## Full lake: identical camera and layout

| PR1698 baseline | Refined world |
|---|---|
| [Before lake](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/before-lake-full-frame-00000.png) | [After lake](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/after-lake-full-frame-00000.png) |

Both actual renderer captures use seed 42, camera `(14743,11000,35000)`, target `(14743,-330,25824)`, time 2, 960×540, 1280m cells, radius 6 and res2=4. The shared terrain/water patch is 15.36km across, with nominal 80m spacing. Blue outside that finite patch is the capture background, not a generated-world boundary. The higher framing includes the entire revised lake.

The baseline's separated rounded bays and nearby tall walls are replaced by a connected, smoother basin. The lake's resting level changes from -348.562m to -330.400m; the actual target bed changes from -403.562m to -601.256m. Water shading remains the baseline material in both views, isolating the world changes from the independent water PR.

[Final dry lake geometry](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/after-lake-full-dry-frame-00000.png)

The dry view uses the same camera and geometry with water hidden. It exposes the broad depression rather than relying on the water surface to conceal the terrain. Fine shore detail is not resolved at this 80m sample pitch, and the terrain texture makes subtle relief harder to read.

## Crest and plateau at ground-relative height

| View | PR1698 baseline | Refined world |
|---|---|---|
| Crest | [Before crest](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/before-crest-player-frame-00000.png) | [After crest](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/after-crest-player-frame-00000.png) |
| Plateau approach | [Before plateau](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/before-plateau-player-frame-00000.png) | [After plateau](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/after-plateau-player-frame-00000.png) |

These comparisons keep camera XZ and look direction fixed, while setting camera Y approximately 1.8m above each version's actual sampled ground. They are ground-relative comparisons, not identical world-space camera positions. Each uses 320m cells, radius 4, res2=5, nominal 10m spacing and 640×360. The visible terrain remains a finite 2.56km patch.

| View | Camera XZ | Before ground / camera Y | After ground / camera Y |
|---|---|---|---|
| Crest | `(9800,19600)` | `1289.900 / 1291.700` | `678.296 / 680.096` |
| Plateau | `(28247,24000)` | `80.461 / 82.260` | `-240.405 / -238.605` |

The crest changes from tall thin walls to sloped ridges in this sampled view. The plateau approach exposes a broader foot. Dark linear surface features and the prominent cracked terrain material remain; no claim is made that every ridge, channel or material transition is artifact-free. Final heights were re-sampled after the drainage correction, and cameras were adjusted before retaining these images.

## Regional overview, including held-out seed 127

| Seed | PR1698 baseline | Refined world |
|---|---|---|
| 42 | [Before seed 42](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/before42-drainage-wet.png) | [After seed 42](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/after42-drainage-wet.png) |
| 127 (held out) | [Before seed 127](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/before127-drainage-wet.png) | [After seed 127](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/after127-drainage-wet.png) |

These are production-evaluator diagnostic maps, **not gameplay screenshots**. Each samples 40.96km at 768² points (53.4m pitch), including regional terrain, realized basin grades and hydraulic corrections. They do not generate Jersey leaves, pocket water, final terrain cells or water shaders, and do not allocate a fine world grid.

The quiet-region and plateau margins blend more broadly. Both seeds retain a large lake with an irregular shoreline, though the overall basin silhouette is still simple and many reaches remain straight. The separate [32×32 actual-terrain lake diagnostic](basin-lakes-final.txt) measures main wet components of 40.45km² in these two seeds, spanning 11.38km and 12.59km, with largest-component wet fractions of 96.2% and 92.9%. Those bounded scalar checks support the lake's scale and connectivity; they do not prove detailed shoreline quality.

[Seed42 regional-only map](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/after42-regional.png) · [Seed42 dry map](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/after42-drainage-dry.png) · [Seed42 graph](evidence/after42-drainage-graph.svg) · [Seed127 graph](evidence/after127-drainage-graph.svg)

Visual iteration rejected an intermediate star-shaped wet footprint and a subsequent version that reduced the lake to small ponds. The final images above use the calibrated basin and dry-shoulder correction; rejected outputs are excluded from this evidence set.

## Method and provenance

Baseline source is PR1698 at `dd4dbea92658e8d18fafba55a31edd3d0c3ae744`. That published source is commit `2a134e1095f48d55e90479b02fd2bb7415a819b8`, captured from the frozen `durham-world-3` executable. Exact command lines, camera transforms, ground samples, mesh bounds and settling observations are stored in the [evidence directory](evidence) in `*-settings.txt` and `*-scene-diagnostics.txt`. Map settings, graph and point/reach tables are retained there too.

| Executable | SHA-256 |
|---|---|
| `durham-baseline` | `a7c83daeb5636728ee70bc5088011e9dfb18cf4db2173bc98bb7ba61db9cff33` |
| `durham-world-3` | `42b7a0c158b7edf10ab496dc77d7727074e6345596b3bab76d10d01631224196` |

Rendering used Vulkan llvmpipe LLVM19 under Xvfb77 on the shared Linux workspace. These are software-renderer observations; no hardware frame-rate or performance claim is made. Capture waits for a stable positive terrain mesh count, a settling heuristic rather than proof of complete streaming. Final world renders used a separate runtime/cache directory so intermediate evaluator outputs could not contaminate the images; this isolation is not a cache-invalidation test.

Raw captures remain under `/workspace/scratch/refinement`; curated PNGs, graph/CSV files and settings are checked in, without large PPMs or raw animation sequences. Performance and implementation limits are described separately in [drainage](drainage.md) and [regional refinement](regional.md).
