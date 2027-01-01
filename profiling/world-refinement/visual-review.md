# World balance: four-seed visual review

[View all archived captures](https://github.com/ramate-io/maybraid/tree/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence)

This follow-up restores ridge mass that broad river grading had erased, adds distinct shallow inlet shelves, and gives long river routes more bends. The tradeoff is prominent: channels now form strongly incised V-shaped corridors, with regular banks and terminal hooks that can look engineered. The result has stronger terrain landmarks, but these images do not establish natural erosion or a realistic drainage network.

The baseline is published PR 1700, commit `2a134e1095f48d55e90479b02fd2bb7415a819b8`. All accepted new images use the frozen `durham-world-6` executable. The [first world-refinement review](presentation-1700.md) preserves the earlier PR 1698 comparison; it is historical.

## Composed terrain, not regional statistics alone

River grading previously erased much of seed 256's authored ridge. These exact runtime ground queries include the composed terrain, whereas the separate regional/Jersey diagnostic is measured before basin grades.

| Sample | XZ | Published PR 1700 ground | Final ground |
|---|---|---:|---:|
| Seed 42 old crest approach | `(9800,19600)` | 678.296m | 1136.386m |
| Seed 256 authored summit | `(10284.402,20480)` | -294.502m | 1375.233m |
| Seed 256 shoulder | `(9109.102,20237.787)` | -225.841m | 662.437m |

[Exact composed-ground probe data](evidence/world6-composed-ground-probes.json).

An intermediate terrain-following river profile raised the seed 256 summit only to 25.028m and lowered the old seed 42 approach to 264.105m. That candidate was rejected. The final cross-valley grade preserves surrounding terrain instead of extending a flat low shoulder over kilometres. This correction was checked with actual ground probes before retaining the final images.

## Matched local views

| Scene | Published PR 1700 | Final world |
|---|---|---|
| Seed 42 crest, 5m mesh pitch | [Before crest](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/published1700-crest-fine-frame-00000.png) | [Final crest](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-crest-fine-frame-00000.png) |
| Seed 71 rough enclave, 5m mesh pitch | [Before enclave](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/published1700-enclave71-oblique-frame-00000.png) | [Final enclave](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-enclave71-frame-00000.png) |

The final crest has a sharper valley and shoulder profile instead of the earlier low rounded rise. The enclave gains visible side cuts and flanks while retaining its broad upper surface. These are geometric changes; the tiled surface material remains similar. [Paired local sheet](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-local-comparison.png).

The crest keeps XZ and look direction fixed, with camera Y set 1.8m above each version's sampled ground: 680.096m before, 1138.186m after. It is a ground-relative comparison, not the same world-space camera. Both use 320m cells, radius 4, res2=6 and a 2.56km finite patch.

The enclave uses the identical world-space camera `(25820,250,13015)` and target `(26219.717,150,13014.541)` in both versions, with 160m cells, radius 4, res2=5 and a 1.28km patch. A preceding candidate's eye-height approach was occluded by nearby terrain; the elevated view compares shape without claiming reliable player clearance or a successful traversal. The cracked ground material itself creates apparent fine relief, so material detail should not be mistaken for recovered terrain geometry.

## Other ridge viewpoints

| Seed 127 authored summit | Seed 256 ridge flank |
|---|---|
| [Summit 127](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-summit127-frame-00000.png) | [Ridge 256](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-ridge256-frame-00000.png) |

Seed 127 shows a connected, sharp rollover and adjoining shoulders rather than a lone needle silhouette. Seed 256 restores substantial mountain mass, but conspicuous white bands remain an unresolved rendering appearance. Hiding all `RefractionWater` meshes leaves this image pixel-identical (zero changed pixels), so the bands cannot be attributed to that water/foam overlay. They are not labeled as snow. [Matched water-visible/hidden control](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-ridge256-control.png).

These are final exploration views, not matched before/after pairs. The seed 256 view looks from its shoulder toward the restored crest; this is more relevant to its steep crest domain than labeling a separate low-lift control point a geographic pass. The regional diagnostic contains a localized maximum slope of 3.744 (about 75°) for this seed. The 10m mesh views inspect the surrounding form; they do not prove every smaller extreme is artifact-free.

## Lake depth and inlet shelves

| Published PR 1700 | Final world |
|---|---|
| [Before full lake](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/after-lake-full-frame-00000.png) | [Final full lake](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-lake-full-frame-00000.png) |
| [Before dry lake](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/after-lake-full-dry-frame-00000.png) | [Final dry lake](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-lake-full-dry-frame-00000.png) |

The final wet image shows separate shallow inlet zones against the deeper basin. The dry shape difference is visually subtle at this scale because the ground material dominates; it should be read alongside the close view and depth measurements, not as a detailed bathymetric map. [Paired lake sheet](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-lake-comparison.png).

The full lake pairs use the identical camera `(14743,11000,35000)`, target `(14743,-330,25824)`, 960×540, 1280m cells, radius 6 and res2=4: a 15.36km patch with nominal 80m spacing. Blue outside the finite patch is capture background, not a world boundary. The dry view hides water and exposes actual terrain geometry; it does not use a substitute lake mesh.

[Seed 42 inlet shelf](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-inlet42-frame-00000.png)

The close view makes the shallow bed visible, but its upstream join also exposes straight, planar-looking water strips and steep regular valley banks. Natural inlet/junction presentation remains unresolved. The sampled target bed is -349.184m, approximately 11.57m below the resting water surface.

The close view targets the actual graded inlet near `(15966,21614)`, with water level -337.617m. Its shelf extends toward `(15630,22870)` and has an authored half-width of 398m. It uses 10m mesh pitch, rather than the 80m full-lake spacing.

The four main lakes retain shallow and deep portions in the bounded actual-terrain diagnostic:

| Seed | Main connected wet area | Wet depth q10 / median / q90 |
|---|---:|---:|
| 42 | 39.19km² | 4.4 / 97.8 / 206.4m |
| 71 | 41.36km² | 3.9 / 91.3 / 216.8m |
| 127 | 39.76km² | 3.0 / 100.4 / 191.1m |
| 256 | 41.59km² | 7.0 / 101.1 / 204.1m |

These are 32×32 samples of each main lake, not an exhaustive bathymetric survey. [Exact diagnostic](evidence/world6-lake-diagnostic.txt) · [Drainage implementation and limits](drainage-balance.md).

The world PR uses the shared PR 1698 water material, **not the independent PR 1699 programmable-water shader**. Old optics can obscure depth differences. The dry geometry, close shelf and numerical samples therefore carry the depth evidence; uniform deep-blue water alone does not establish a uniform bed.

## Four preselected seeds

| Seed | Published PR 1700 | Final world |
|---|---|---|
| 42 | [Before 42](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/published1700-seed42-drainage-wet.png) | [Final 42](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-seed42-drainage-wet.png) |
| 71 | [Before 71](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/published1700-seed71-drainage-wet.png) | [Final 71](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-seed71-drainage-wet.png) |
| 127 | [Before 127](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/published1700-seed127-drainage-wet.png) | [Final 127](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-seed127-drainage-wet.png) |
| 256 | [Before 256](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/published1700-seed256-drainage-wet.png) | [Final 256](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-seed256-drainage-wet.png) |

[All final seeds together](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-four-seeds.png) · [Regional-only 42](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-seed42-regional.png) · [Dry 42](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-seed42-drainage-dry.png).

These are production-evaluator diagnostic maps, **not gameplay screenshots**. Each samples 40.96km at 768² points (53.4m pitch), including regional terrain, realized basin grades and hydraulic corrections. They omit Jersey leaves, pocket water, final terrain meshes and water shaders, and do not allocate a fine world grid. Top is -Z; right is +X. Dry height colors clamp to -200…1500m; water color saturates at 40m depth. Consequently these maps cannot distinguish 100m from 200m depths by color.

The seeds were chosen in advance, not sampled randomly. The maps show varied lake orientation, inlet position and relief, but repeat the same broad west-ridge/east-plain-and-plateau arrangement. They are four case studies, not statistical coverage or proof of varied long-distance exploration.

## Realism and exploration assessment

- **Landmarks:** restored ridge mass and distinct lake shallows provide clearer large-scale destinations and transitions. Quiet areas remain visibly different from the ridge/enclave regions in the coarse field.
- **Routes:** incised corridors suggest descents, crossings and constrained approaches, but regular V-sections, long diagonal reaches, crossing/junction tangles and hooked/capped tributaries still look authored. No navigation, collision or locomotion playthrough was performed.
- **Local readability:** the matched fine views and extra ridge viewpoints inspect actual generated geometry. The busy cracked/tiled terrain material, finite capture boundaries and local steepness complicate interpretation; the renderer is not an erosion simulator.
- **Diversity:** the four seeds vary the same regional template. This is evidence of controlled variation within that template, not distinct regional ecosystems or a complete exploration experience. Vegetation, settlements and travel gameplay are outside this terrain-playground review.

## Reproduction and provenance

All stills use shader time 2 and fixed cameras. [Capture index with exact cameras, layout and counts](evidence/world6-capture-index.csv). Complete commands, actual camera transforms, sampled ground, mesh counts and settling observations are stored in the [evidence directory](evidence) in `*-settings.txt` and `*-scene-diagnostics.txt`. Capture waits for stable positive terrain mesh counts; that heuristic does not prove complete streaming. Final 6 uses a separate runtime/cache directory to avoid intermediate cache contamination; this isolation is not a cache-invalidation test.

| Executable | SHA-256 |
|---|---|
| Published `durham-world-1700` (same binary as world 3) | `42b7a0c158b7edf10ab496dc77d7727074e6345596b3bab76d10d01631224196` |
| Final `durham-world-6` | `70f8c742f862a6d24c9c6a776f65731a265447701eca8202cba140cbffe0bb11` |

Only curated PNGs, graph/CSV data, settings and diagnostics are included. Raw captures remain under `/workspace/scratch/refinement/world6-*`; rejected intermediate 4/5 outputs are excluded from the final comparisons. Rendering used Vulkan llvmpipe LLVM 19 under Xvfb 77. These are software-renderer observations, with no hardware-performance claim. See [regional balance](regional-balance.md), [drainage balance](drainage-balance.md) and the [review index](README.md) for numerical checks and performance evidence.
