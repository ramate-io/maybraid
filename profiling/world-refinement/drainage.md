# Drainage refinement

The final implementation passes the central 268-test suite and the three-seed
regional lake diagnostic. The measured main wet components cover 40.4–41.9 km²
and span 10.6–12.6 km. Matched rendered lake views and coarse maps were inspected; see the
[visual review](visual-review.md) for observed improvements and limits. Cold generation and sample
cost remain substantially above the earlier implementation.

## Final authoring

Routes survey seven lateral candidates per station and jointly minimize high
ground, lateral movement and changing curvature. Sink connections survey five
points per candidate corridor while retaining the strict predecessor order that
prevents cycles. Two bounded corner-cutting passes preserve graph endpoints.
A subsequent Ramer–Douglas–Peucker pass has a 0.99 m chord tolerance, below the
1 m contract. It runs after the original route's relief survey, so removing
straight vertices does not hide an intervening ridge, but before exact lake-mouth
splits and hydraulic level interpolation. The default has eight survey stations;
the configured maximum is 17. No adaptive or fine-terrain survey is used.

Valley shoulders respond to sampled incision and remaining owner clearance.
Deeper cuts reserve wider falloff; confinement changes floodplain width. Broad
grading is depression-only and targets water level plus 12 m, recorded explicitly
as `BasinReach::valley_floor_clearance`. The narrow protected hydraulic channel
supplies the wet bed. This separation prevents the large lake's hidden coverage
from flooding broad straight-sided valley strips.

The main lake uses one terrain-relative affine depression. Its long axis follows
a 16-direction opposing-shoulder survey. A fixed 13×9 lattice clipped to the
ellipse samples 73 coarse heights. The 80th-percentile height is mapped to the
solved lake level minus 60 m; relief around that reference is retained at a scale
in [0.25, 1], selected from the 10th–90th percentile range. `reference_height`,
`reference_level` and `retained_relief` are explicit resolved-plan fields and
appear in debug identity. This calibrates a large wet basin while allowing high
regional ridges to remain above water, without a prescribed island mask.

At default scale the core is approximately 8.95×5.16 km. Its entire affine fade
lies behind the existing three overlapping hydraulic supports, including an
80 m boundary inset tested at 128 angles. The supports were not enlarged for
this calibration. Full residual restoration retains the graded terrain; flat
protected necks connect supports without adding directed lake current. The
complete grading and correction bounds are owned by one bounded HCSG feature.

The regional height closure, closed/open level graph and hydraulic body identity
remain in use. No new noise field, stamp enum variant, fine generation or consumer
query-radius expansion was added. These remain bounded drainage recipes rather
than a divide-accurate erosion or continent-wide routing simulation.

## Validation

[Central test log](basin-tests-final.txt): all **268 tests passed**. Added checks
cover the one-metre route corridor in both directions, exact shared junctions,
configured path budgets, varied contained shoulder widths, dry valley banks
inside lake coverage, preserved high terrain, full fade containment, and actual
regional lake extent/connectivity. Existing three-seed wet-neck tests, shared
levels/DAG, negative coordinates, reverse discovery, eviction/rebuild,
cancellation/retry and local-gather continuity also pass.

The regional lake check samples actual HCSG regional terrain after every feature's
grade and hydraulic correction, on a fixed 32×32 diagnostic grid. It requires a
four-neighbour main component of at least 18 km², at least 8.5 km along the lake
axis, containing at least 85% of wet samples. Separate 101-point neck tests cover
channels smaller than diagnostic pixels. All checks leave fine-terrain stores
empty. [Raw lake diagnostic](basin-lakes-final.txt).

| Actual regional result | Seed 42 | Seed 71 | Held-out seed 127 |
| --- | ---: | ---: | ---: |
| Main connected wet area | 40.447 km² | 41.933 km² | 40.447 km² |
| Long-axis wet extent | 11,375 m | 10,562.5 m | 12,593.75 m |
| Largest component / wet samples | 96.2% | 96.3% | 92.9% |
| Retained regional relief | 81.6% | 53.6% | 25.0% |
| Reference regional height | 107.71 m | 110.18 m | 334.98 m |
| Designed reference bed level | −390.40 m | −487.44 m | −382.92 m |

These are coarse cell-area estimates, with roughly 406×281 m samples. The
component can include connected mouth pixels; it is not an exact shoreline
polygon or proof of player-scale navigation.

## Performance

Three consecutive central runs used the final source with the GPU idle. Values
are **median (minimum–maximum)**; outliers remain included. Raw logs:
[run 1](basin-perf-final-1.txt), [run 2](basin-perf-final-2.txt),
[run 3](basin-perf-final-3.txt).

| Metric | Seed 42 | Seed 71 | Held-out seed 127 |
| --- | ---: | ---: | ---: |
| Cold complex generation, ms | 43.843 (41.954–63.868) | 42.948 (41.491–43.777) | 44.357 (40.656–47.047) |
| Warm cached lookup, µs | 1.222 (1.144–1.544) | 1.206 (1.140–1.213) | 1.198 (1.135–1.226) |
| Feature realization, ms | 1.972 (1.911–3.020) | 1.787 (1.778–1.897) | 1.750 (1.744–27.888) |
| Grade + hydro sample, µs | 8.623 (8.515–9.792) | 11.225 (11.146–12.029) | 11.200 (9.869–11.257) |

| Deterministic work/payload | Seed 42 | Seed 71 | Held-out seed 127 |
| --- | ---: | ---: | ---: |
| Coarse height evaluations | 4,643 | 4,806 | 4,851 |
| Hydraulic nodes | 733 | 882 | 900 |
| Maximum local contributors observed | 16 | 14 | 18 |
| Maximum path turn | 4.25° | 4.64° | 4.26° |
| Shoulder falloff | 730–2,560 m | 730–2,560 m | 741–2,560 m |
| Plan/proposal capacity estimate | 35,756 B | 37,640 B | 37,680 B |
| Shallow node capacity estimate | 407,040 B | 474,624 B | 479,232 B |
| Fine cells generated | 0 | 0 | 0 |

Compared with the earlier baseline (roughly 9 ms cold generation, 4.3 µs sampling
and 394–405 nodes), this still costs about **4.8× cold generation** and **2–2.6×
sampling**. The first refinement retained 1,471–1,503 nodes; simplification reduced
that by 40–50%, with no larger path turns and no lost graph connections. It did
not remove the additional coarse surveys or the wider transition support.
The first run also had a 27.888 ms realization outlier for seed 127; its 1.750 ms
median must not obscure that observation.

Measurements use an unoptimized development/test build on the same container as
the baseline. Capacity estimates exclude allocator/index overhead and GPU data.
Warm lookup retrieves a cached plan; sampling includes contributor instrumentation
and a constant incoming-height fixture. These are not player-frame, GPU-render
or mesh-build timings. Pure diagnostic/HCSG plan parity passed for every seed.

## Visual evidence and remaining limits

Two rejected intermediate map sets informed the final changes. World1 flooded
broad valley strips and exposed squared lake-support ends. World2 fixed those
arms, but center-only lake calibration left small isolated ponds. Both failures
were missed by earlier unit tests; the actual-regional lake regression was added
as a result. The first refinement's raw timings remain in
[basin-perf-first.txt](basin-perf-first.txt) for comparison, not as final results.

Final maps and matched lake renders retain a large connected basin without the
repeated lobe outlines or squared radial arms. Seed 42 remains centered near
`(14743, 25824)` with water level `−330.40 m`; point CSVs are authoritative for
other seeds. Broad oval/bean basin shapes, long straight reaches and the busy
terrain material remain visible. Coarse connected spans can include inlets and
protected necks; they are not precise open-water diameters. These representative
views do not establish every shoreline, collision surface or player-scale bank.
