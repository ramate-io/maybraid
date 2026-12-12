# Drainage and bathymetry balance

This follow-up addresses the PR1700 review: retain the less lobed shoreline,
restore distinct submerged places and small water features, and make lowland
rivers less straight without forcing steep channels into arbitrary bends.
The earlier [drainage report](drainage.md) records the previous implementation
and its measurements; its timing table is not a result for this candidate.

## Changes

The lake keeps its terrain-relative depression and hydraulic coverage. Up to
three spatially distinct inlets receive submerged sediment shelves, selected by
contributing area. A fixed shoreline search follows each actual inlet through
the graded regional field. Shelves extend up to 1.3 km inward from that crossing;
their target depth depends on contributing area. Raise-only composition keeps
existing dry terrain and shoreline intact. A deeper trough follows the existing
valley-aligned protected necks. A smooth wet-depth gate prevents that trough from
cutting emergent ridges: at or above the water level it is exactly identity.
Protected hydraulic necks remain the deliberate navigable crossings.

These are spatially related bed features, not independent floor noise. Their
bounded grades preserve a capped amount of incoming detail relative to sampled
coarse reference heights. Shelf targets remain below water even at the maximum
retained offset. The same optional reference mechanism preserves local valley
relief around the broad dry floodplain grade, with its lowest target still 4 m
above the river surface. Narrow hydraulic channels supply their own wet beds.
All operators and vectors are constructed when immutable features are realized,
not during height sampling. Complete bed-feature support is included in the
lake feature reservation.

Route selection uses the existing seven-lane survey. Mobility now responds to
local station slope and confinement, so one steep upstream section does not
suppress bends throughout a long lowland reach. Terrain cost carries more weight
relative to curvature and extra length. Lowland bend preferences remain bounded
by the surveyed corridor; steep or confined stations receive little or none.
No new route height samples or larger vertex budgets were added. The existing
1 m simplification and shared graph endpoints remain. Simplification now checks
both horizontal displacement and surveyed-height interpolation error; a straight
map trace must not discard a real crest or valley breakpoint.

Hydraulic grade now follows the sampled terrain profile through a monotone
downhill envelope, with exact graph endpoint levels and flat lake intervals.
The previous single straight endpoint ramp cut triangular wedges across high
shoulders before the incoming terrain descended. The new profile reuses the
height samples already taken for shoulder reservation, rather than surveying a
fine terrain grid. The regression exercises the production solve order, including
joint path/profile simplification before mouth insertion and grade calculation.
A direct grading-only test initially missed that ordering and was replaced.

Pocket-water conflicts are handled separately in the canonical authoring leaf:
actual authored pocket-node support is compared with major-node support instead
of rejecting a whole leaf touched at one corner. Full lake residual support
remains excluded. This does not filter pockets independently in consumers or
expand their discovery queries. See the accompanying pocket-support regression
and four-seed authored-feature counts.

## Composed terrain and ridge preservation

Final scene probes exposed a problem that regional-only landmark checks missed:
overlapping 2.56 km river grading fades pulled distant high shoulders toward
nearly flat floors below −200 m. The affected seed-256 summit was already erased
in published PR1700; the intermediate world5 improved it but still left only
25 m of final ground beneath a roughly 1375 m regional/Jersey summit. Downhill
profile preservation alone did not solve this.

Final basin grades use an explicitly stored cross-valley slope of 0.2–1.45
metres per metre, selected from the existing incision/confinement survey.
Outside the dry inner floor, their target rises toward native ground and is
capped at incoming terrain. This stops distant flat-floor cuts without raising
artificial bank walls. Compact fade, wet centerlines, lake bathymetry and graph
routing are unchanged. The optional profile defaults off for other grades and
reuses the existing footprint-distance calculation. Exact outside identity now
returns before grade/reference evaluation.

The composed-overlap and actual seed-256 summit regressions pass. More
importantly, final scene probes verify the correction through actual generated
terrain, rather than only the regional field:

| Actual ground probe | XZ | Published PR1700 | Rejected world5 | Final world6 |
| --- | --- | ---: | ---: | ---: |
| Seed 42 crest | `(9800, 19600)` | 678.296 m | 264.105 m | **1136.386 m** |
| Seed 256 summit | `(10284.402, 20480)` | −294.502 m | 25.028 m | **1375.233 m** |
| Seed 256 shoulder | `(9109.102, 20237.787)` | −225.841 m | 141.543 m | **662.437 m** |

[Final actual-probe settings and diagnostics](drainage-balance-ground-probes.txt).
The summit and shoulder now match the corresponding incoming regional/Jersey
landmarks at these probes. This verifies the specific dry-ridge correction,
not every valley or collision surface across the world.

## Validation

The final world6 central union passed **282 tests**: [raw test log](drainage-balance-tests.txt).
The production-order regression preserves five meaningful vertical profile
breakpoints on a straight map trace; a genuinely linear XZ and height profile
still simplifies to its two endpoints. Other new checks cover downhill grade,
lowland bends beyond an upstream confined section, dry-ridge identity and smooth
wet-depth transition, retained local valley detail, dry floodplain clearance and
gentle-versus-steep synthetic routing. Existing endpoint/lake-level continuity,
wet-neck, owner support, deterministic discovery and cancellation checks pass.

The actual-regional lake diagnostic also passed for **42, 71, 127 and 256**.
It evaluates all basin grades and hydraulic corrections over the real regional
field on a bounded 32×32 sample grid. Fine-terrain stores remain empty.
[Raw lake, shelf-coordinate and route diagnostics](drainage-balance-lakes.txt).

| Diagnostic | Seed 42 | Seed 71 | Seed 127 | Seed 256 |
| --- | ---: | ---: | ---: | ---: |
| Largest wet component | 39.19 km² | 41.36 km² | 39.76 km² | 41.59 km² |
| Long-axis wet extent | 11.375 km | 9.750 km | 11.375 km | 10.156 km |
| Largest component / wet samples | 94.8% | 95.0% | 91.3% | 94.1% |
| Depth q10 / median / q90 | 4.4 / 97.8 / 206.4 m | 3.9 / 91.3 / 216.8 m | 3.0 / 100.4 / 191.1 m | 7.0 / 101.1 / 204.1 m |
| Shallow / medium / deep samples | 96 / 172 / 94 | 94 / 188 / 99 | 96 / 205 / 80 | 97 / 177 / 113 |
| Contiguous shallow probes per inlet shelf | 33 / 33 / 55 | 55 / 33 / 44 | 44 / 55 / 77 | 44 / 33 / 33 |
| Gentle-reach mean sinuosity | 1.033 | 1.028 | 1.036 | 1.032 |
| Steep-reach mean sinuosity | 1.071 | 1.070 | 1.072 | 1.068 |

Shallow means under 30 m; medium is 30–150 m; deep is at least 150 m. Grid
samples can include connected river pixels, so depth q10 and wet extent are not
pure lake-interior statistics. The explicit inlet-shelf probes additionally
verify contiguous 2.5–35 m deep sections anchored to authored inlets. These
coarse observations support distinct bed regions and connectivity; they do not
prove detailed shore morphology or player navigation.

Sinuosity is route length divided by endpoint distance. Gentle and steep classes
use whole-reach endpoint regional gradients below 0.006 and at least 0.012,
respectively. The steep class still has the higher mean in these actual worlds:
terrain avoidance and locally gentle sections can bend an otherwise steep reach.
Only the added bend preference is suppressed at steep/confined stations; these
numbers do not establish that every steep river is optimally routed. Rejected
world4 had gentle means around 1.005–1.020; the final means improve modestly,
not dramatically. Rendered review remains necessary.

## Bounded work and measured cost

The shelf locator examines at most six candidate inlets and accepts at most
three shelves. Each search has at most 17 coarse probes and six bisection steps;
accepted short paths receive bounded reference samples. Route profiles reuse
the existing survey. No fine cells or larger route-vertex budget were introduced.
Preserving meaningful height breakpoints nevertheless retains more vertices than
horizontal-only simplification, and those vertices produce real hydraulic work.

Three final world6-source runs were measured with CPU/GPU idle. Values below are
**median (minimum–maximum)**; no slow samples were discarded. Raw logs:
[run 1](drainage-balance-perf-1.txt), [run 2](drainage-balance-perf-2.txt),
[run 3](drainage-balance-perf-3.txt).

| Timing | Seed 42 | Seed 71 | Seed 127 | Seed 256 |
| --- | ---: | ---: | ---: | ---: |
| Cold complex generation, ms | 61.185 (53.073–72.668) | 65.197 (61.420–103.787) | 53.326 (53.311–59.758) | 53.030 (52.527–62.472) |
| Warm cached lookup, µs | 1.156 (1.150–1.242) | 1.169 (1.143–1.175) | 1.177 (1.173–1.242) | 1.167 (1.165–1.169) |
| Feature realization, ms | 3.805 (2.656–4.341) | 2.052 (2.040–2.858) | 2.173 (2.017–2.317) | 2.128 (2.124–2.609) |
| Grade + hydro sample, µs | 13.083 (12.728–14.867) | 14.815 (14.078–15.357) | 13.655 (13.366–14.635) | 16.555 (15.635–16.707) |

| Deterministic work/payload | Seed 42 | Seed 71 | Seed 127 | Seed 256 |
| --- | ---: | ---: | ---: | ---: |
| Coarse height evaluations | 4,718 | 4,875 | 4,929 | 4,794 |
| Hydraulic nodes | 1,368 | 1,385 | 1,409 | 1,399 |
| Maximum local contributors observed | 26 | 28 | 34 | 36 |
| Maximum path turn | 11.39° | 17.01° | 16.40° | 13.24° |
| Plan/proposal capacity estimate | 52,288 B | 53,104 B | 53,296 B | 53,216 B |
| Shallow node capacity estimate | 574,464 B | 588,288 B | 594,432 B | 576,000 B |
| Fine cells generated | 0 | 0 | 0 | 0 |

This remains a material cost increase. Against published PR1700's same-seed
medians (43–44 ms cold generation, 8.6–11.2 µs sampling), seeds 42/71/127 now cost
about **20–52% more cold generation and 22–52% more sampling**. Hydraulic nodes
rose from 733/882/900 to 1,368/1,385/1,409. Additional meander geometry, retained
vertical breakpoints and local-detail evaluation are real work that horizontal-only
simplification had omitted. Cheap cached retrieval does not remove that work;
warm lookup remains around 1.16–1.18 µs.

Against PR1698's approximately 8.4–9.4 ms cold generation and 4.3 µs sampling,
current cold medians are roughly **5.6–7.8×** and sample medians **3.0–3.9×**.
No overall performance or frame-rate improvement is claimed. Seed 256 has no
directly matched earlier diagnostic in those reports. Cold timings varied
substantially even in these quiet runs: seed 71 reached **103.787 ms**, and that
outlier remains in the raw log and displayed range. The median is not a worst-case
latency guarantee.

These are unoptimized development/test measurements, not GPU frame times or
complete mesh-build costs. Sampling includes contributor instrumentation and a
constant incoming-height fixture. Capacity estimates include retained route
reference buffers but exclude nested bathymetry buffers, allocator/index overhead
and GPU data; node estimates are shallow. All four seeds pass pure/HCSG parity.

## Visual review status and limits

Intermediate maps were rejected for overly straight trunks and triangular ridge
cuts; later actual probes rejected the broad-shoulder summit erasure described
above. Final world6 passes the 282-test union and the actual dry-ridge probes.
The [completed four-seed visual review](visual-review.md) confirms restored
ridge mass and visible inlet shallows, while retaining the regular banks,
straight inlet joins and rendering limitations in the evidence. These are
incremental improvements, not a claim that drainage realism is resolved.

The system remains a bounded authored drainage model. Shelf/trough placement is
inlet- and valley-related, not sediment transport or erosion simulation. Some
long straight spans, abrupt network junction angles and spatial crossings remain;
the narrower rising valley profile does not redesign graph topology. Strong affine
lake compression still affects incoming detail outside the locally retained bed
features. Depth distributions, geometry tests and the verified landmark probes
establish specific behavior, not a blanket claim of artifact-free terrain.
