# Regional transitions and detail control

This refinement targets the artificial structure edges and high-frequency spires observed in PR #1698. The baseline diagnostic measured crest P95 slope **6.01364 rise/run (80.6°)** and a mean absolute Jersey height change of **178.659 m**. The rough enclave measured P95 **2.83490**; the quiet plain and plateau measured **0.02007** and **0.00499** respectively. Baseline evidence is retained in `profiling/regional-water/`.

## Diagnosis

The issue is more than additive noise. Massif lobes use affine operators with a scale greater than one; their ordered sequence multiplies the incoming **absolute** elevation. A stamp at a regional crest around 1 km therefore receives a much larger lift than the same local stamp near sea level. The complete result then fades at the Jersey leaf boundary over a fixed **20 m**, regardless of leaf size. That converts excess elevation into narrow artificial walls. The old base-noise ladder also halves amplitude while doubling frequency, so every octave contributes a comparable slope scale.

The previous regional cap used one noisy ellipse with an approximately 1.4 km margin; changing its boundary noise alone left a recognizable isolated geometric platform. The range used one constant-width corridor with an almost uniform lift.

## Changes

- Jersey authoring and evaluation now use a stable regional **leaf datum**. Grading surveys return elevations relative to that datum, and affine operations receive local height rather than world altitude. The datum is stored with the immutable operation and included in its debug-derived mesh identity.
- The complete leaf receives a smooth displacement budget proportional to its short dimension, capped at 100 m before character scaling. A `tanh` limiter preserves small detail while preventing repeated affine amplification from consuming the regional silhouette. Roughness, density, strength, and broad relief remain separate controls. This limits accidental displacement, not the angle of every cliff.
- Enabled Jersey leaves ease over **25% of their short dimension**, rather than a universal 20 m. The displacement budget scales with that same feature dimension, keeping the boundary's artificial slope contribution from growing with leaf size. The original disabled-character path keeps its original operation order and edge fades exactly.
- Enabled base noise uses amplitude decay **0.38** per octave while frequency doubles, so successively smaller bands contribute diminishing slope scales. The legacy disabled path retains decay 0.5. `spectrum_revision = 2` explicitly invalidates old base mesh identities.
- Regional plains, tablelands, and ranges use overlapping compact elliptical **influence kernels**. Their height targets are normalized before applying union coverage: overlap blends shoulders rather than adding multiple mountain lifts. Quintic transitions match value, slope, and curvature to the incoming terrain at each kernel's exterior. Several seeded shoulders produce a variable-width range and an asymmetric tableland with broad feet and one more confined margin. Quiet character transitions are also broader.

All kernels remain inside the existing regional allocation and every operation retains its final cell-domain bound. HCSG discovery, immutable caching, canonical order, and the `RegionalTerrain` survey API are unchanged. Neither regional planning nor Jersey authoring generates fine terrain. Basin and watershed implementation is outside this change.

## Validation and capture setup

The added regression applies an actual rugged-massif construction at two regional datums separated by 1400 m and compares local height changes across the leaf. It requires nonzero surviving detail, translation-invariant displacement, and exact exterior identity. A second regression checks overlapping tableland shoulders for non-stacking and a vanishing foot slope. Existing cold-order, eviction, reseed, negative-coordinate, 160/320/640 m boundary, rough-enclave, and legacy-parity checks remain in place.

The manual `regional_diagnostic` now runs seed **42** and held-out seeds **71** and **127**. It reports the P95 slopes of the base, regional, and Jersey-composed stages separately, plus final P99/max slope and mean/max Jersey displacement. Its new query timing averages fourteen height calls per sample (the composed value/gradient and base/regional comparison gradients), so it must not be compared directly with the old six-query timing mixture.

Root coordinates compilation, diagnostics, and matched actual captures. Primary seed-42 views are crest `(10240,20480)`, quiet plain `(29722,13082)`, rough enclave `(25288,13696)`, and plateau center `(28247,30614)` with a southern transition near `(28247,25000)`. A suggested crest camera `(9800,1450,19600)` looking toward `(10400,1100,20700)` needs ground-clearance verification against each generated scene. Coarse overviews cover `(0,0)..(40960,40960)`. The camera and rendering settings must be held fixed for before/after comparisons.

The final coordinated suite passed **268 tests**, including **93 Durham tests** and **46 terrain-stamps tests**, with the new datum-translation and envelope-foot regressions ([test log](basin-tests-final.txt)). The complete `maybraid-world` check also passed (`/tmp/world-refinement-world-check3.log`). The three-seed regional diagnostic passed in a subsequent quiet run. Actual matched high-angle and ground-relative crest renders were inspected and establish the removal of the extreme needles in this seed-42 scene. Remaining structural limits include one coarse arrangement per allocation and no connected cross-allocation mountain routing.


## Measured terrain changes

The final quiet refinement diagnostic is preserved in [regional-diagnostic.txt](regional-diagnostic.txt). Like the PR #1698 baseline, it gathers a 2 km domain and samples the actual twelve Jersey bands on a 32 × 32 grid at 50 m spacing. Slopes use central differences at ±5 m. These observations exclude watershed correction.

| Seed 42 domain | Before height range (m) | After height range (m) | Before mean absolute Jersey change (m) | After mean absolute Jersey change (m) | Before P95 slope | After P95 slope |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Plain | 11.558 | 8.381 | 0.000 | 0.000 | 0.02007 | 0.01359 |
| Rough enclave | 542.517 | 219.445 | 57.279 | 19.652 | 2.83490 | 0.69426 |
| Plateau | 6.486 | 11.249 | 0.004 | 0.003 | 0.00499 | 0.01556 |
| Crest | 1499.469 | 325.546 | 178.659 | 16.653 | 6.01364 | 0.68622 |

Crest P95 slope falls from approximately **80.6° to 34.5°**. Its mean absolute Jersey displacement falls from **178.7 m to 16.7 m** while the same **92 occupied leaves** remain, so the improvement is not simply the removal of local features. The rough enclave retains a **219 m** height range and P95 slope roughly **51 times** the quiet plain's. The plateau now has modest broad variation rather than an almost perfectly level interior.

| Seed / domain | Base P95 slope | Regional P95 slope | Composed P95 slope | Composed P99 slope | Maximum sampled slope | Height range (m) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 42 crest | 0.51881 | 0.42939 | 0.68622 | 0.91939 | 1.21414 | 325.546 |
| 71 crest | 0.53469 | 0.45292 | 0.59962 | 0.82926 | 1.10429 | 355.855 |
| 127 crest | 0.47930 | 0.37391 | 0.53794 | 0.70001 | 0.91007 | 373.290 |
| 42 enclave | 0.84214 | 0.25591 | 0.69426 | 1.14582 | 1.48906 | 219.445 |
| 71 enclave | 0.86330 | 0.26042 | 0.75102 | 1.09787 | 1.30403 | 211.910 |
| 127 enclave | 0.68444 | 0.20533 | 0.74834 | 1.05525 | 1.77871 | 219.722 |

The held-out seeds show the same separation: crest detail remains bounded in the sampled domains, while rough enclaves retain steeper local features. This is a sampled observation, not a proof of a global maximum slope. The normal regression specifically guards the altitude-amplification mechanism rather than imposing one maximum angle on all terrain.

### Quiet-run CPU measurements

The [final diagnostic log](regional-diagnostic.txt) replaces the early run made concurrently with rendering. It completed in **1.45 s** on the shared Linux x86-64 cloud VM (AMD EPYC 9V74, five visible CPUs), using the unoptimized development/test build. No rendering ran alongside this measurement.

| Domain / seed | Regional pull (µs) | Jersey pull (ms) | Amortized query (µs) |
| --- | ---: | ---: | ---: |
| Plain / 42 | 2517 | 10.307 | 3.438 |
| Enclave / 42 | 64 | 12.205 | 10.763 |
| Plateau / 42 | 89 | 6.895 | 3.590 |
| Crest / 42 | 56 | 12.315 | 10.174 |
| Crest / 71 | 53 | 10.604 | 11.832 |
| Crest / 127 | 83 | 8.612 | 9.871 |

Each seed starts a new HCSG session, then shares that session across its four domains. The first regional pull is cold; later pulls may reuse regional nodes and Jersey ancestors. These are one-run CPU observations, not a controlled production benchmark. The sampling mixture changed from six to fourteen height calls per sample, so the query column does not establish a speedup over PR #1698. Streaming, cache-retention growth, mesh memory, frame-time cost, and 8 GB unified-memory behavior remain unmeasured by this diagnostic.

### Inspected rendered improvement

| PR #1698 baseline, 1.8 m above ground | Refinement, 1.8 m above ground |
| --- | --- |
| [Baseline crest pinnacles](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/before-crest-player-frame-00000.png) | [Refined crest slopes](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/after-crest-player-frame-00000.png) |

The baseline crest scout and true player-height captures show tall narrow pinnacles and wall-like slopes. The refined scene instead shows continuous sloping ground and rounded ridges without those extreme needles. This agrees with the reduced Jersey displacement and sampled slope distributions. Local relief remains; the change is not a flat replacement surface.

The player-height pair keeps **seed 42**, camera XZ **(9800,19600)**, viewing direction, 640×360 output, shared **320 m cells**, radius **4**, and **res2=5** (nominal 10 m sampling). Camera Y changes from **1291.7 m** to **680.0963 m**, because sampled ground changed from **1289.900 m** to **678.2963 m**. The target Y changes by the same amount, retaining the original viewing direction. This is a ground-relative comparison, not an identical absolute camera. Exact [before settings](evidence/before-crest-player-settings.txt) and [after settings](evidence/after-crest-player-settings.txt) are retained.

The close views cover a finite **2.56 km** patch; distant patch edges are not holes in an unbounded generated world. Long dark surface lines remain visible, so this report does not certify their absence.

The final plateau ground-relative view shows a broad sloped foot rather than the earlier abrupt-sided rise. Camera Y is −238.605 m above sampled ground −240.405 m, with the original XZ and viewing direction retained. Final ground was re-sampled after the basin changes. The plateau's broad geometric silhouette and prominent terrain material remain visible. These inspected cases establish the intended improvement, not complete long-distance/player-route quality. See the [final visual review](visual-review.md) for lake, crest and plateau comparisons and provenance.
