# Regional drainage and realization (#1691, #1693)

## Architecture

`terrain-watersheds::basin` owns immutable `BasinPlan`, canonical point and reach
keys, feature descriptors, and bounded planning configuration. Durham's
`BasinCell` surveys a 10.24 km allocation through `RegionalTerrain`; a
`DrainageComplexCell` resolves the constituent 4 × 4 proposals. It never requests
fine terrain or a neighboring resolved complex. Empty and disabled plans are
explicit cached values.

Each allocation surveys at most nine candidate sinks and supplies two seeded
tributaries. The owner chooses an interior lake site, connects proposals in a
strict acyclic order, collapses inundated junctions to the lake level, solves
downhill levels, accumulates catchment area and derives downstream widths.
Paths sample bounded lateral alternatives from the regional field. Exact
ellipse-union mouth intersections split graded paths so reaches remain level
inside their receiving lake. Optional spillways end at a separate internal
terminal sink; closed lakes are also generated.

`BasinFeatureCell` has a reversible owner-and-slot ID. Discovery asks the owning
complex for its descriptors, whose bounds include valley falloff and maximum
hydraulic correction support. Realization validates every node against that
reservation and rejects an invalid whole feature; it never silently drops a
segment. Terrain consumes feature grading once, after regional and Jersey
operations; `HydroComplexCell` gathers the same feature nodes alongside pockets.
Pocket conflicts are decided at their authored leaf, avoiding consumer-dependent
decisions. Dry valley grading alone neither excludes pockets nor enters
Richmond's hydraulic exclusion test.

Seven asymmetric rotated bowls form a lake about 10 km across. Local-scale
shore noise, exposed shore backfill, minimum-containment cliffs and shelf
beaches reuse the existing node machinery. One shared elongated residual mask
restores incoming terrain as a ridge island. Channel clearance protects mouths
and a deterministic spanning tree of internal lake necks. These flat neck
nodes carry no directed current; they ensure shallow overlap saddles cannot
isolate a bay after backfill. Geneva groups plan features by authored body
key, yielding one name for the lake across all terrain cells and one for the
connected river system. Nodes additionally share a hydraulic connection key.

## Reproduction

Default complex bounds are X/Z `[0, 40960]`, with Y `[-40960, 40960]`. Use
seed **42** for a closed lake and **71** or **127** for a spillway. Lake location
is terrain-dependent; read the lake feature's points and extent from the plan
instead of assuming a fixed center. Negative-coordinate fixtures use the
adjacent complex `[-40960, 0] × [0, 40960]`.

The pure coarse entry point is
`DrainageComplexCell::build_plan(owner, seed, &config, regional_height)`;
`BasinFeatureCell::realize` provides the exact terrain grades and hydro nodes
used by the worker. The overview command and evidence manifest in this
directory document executable capture commands, coordinates and measured costs.

## Tests and verification scope

Added tests cover downhill directed paths, cycle detection, confluence area,
closed-lake levels, exact mouth levels, empty proposals, negative coordinates,
reversed discovery and complete effect containment. Durham tests cover
reversible feature IDs, cold generation, cancellation during dependency
discovery followed by retry, eviction/rebuild, zero fine terrain cells during
planning, and equality of full/local hydraulic gathers at 160/320/640 m seams.
Three seeds additionally sample every protected lake neck after combined
grading/backfill and require at least 5.9 m clearance along the connected route.
These are implementation test cases; the central validation report records
which commands passed on this machine.

The first actual CPU overview was inspected. Repeated Y tributaries and round
lobes prompted a second geometry pass: seeded survey offsets and headwater
directions, wider terrain-guided path bends, asymmetric bays and one shared
ridge mask. Subsequent captures belong to the common evidence report. The CPU
diagnostic renders actual generated scalar fields; it does not establish
player movement, collision, swimming or GPU water quality.

Run the opt-in cold/warm diagnostic with:

```sh
cargo test -p durham basin_generation_diagnostic -- --ignored --nocapture
```

It prints cold plan generation, 10,000 warm lookups, feature realization,
16,384 grade-plus-hydro samples, local contributor maxima, graph/node counts
and HCSG store sizes for seeds 42 and 71. Retained plan/proposal estimates use
`Vec` capacities and `size_of`; node storage is explicitly a shallow capacity
estimate. Allocator overhead, indexes, shared regional state and GPU resources
are excluded. The diagnostic asserts zero fine terrain cells.

## Measured CPU diagnostic

The central test run passed all basin tests, including wet neck routes,
cancellation/retry and local-gather continuity. The opt-in diagnostic also
passed; its complete output is [basin-perf.txt](basin-perf.txt).

| Metric | Seed 42, closed lake | Seed 71, spillway |
| --- | ---: | ---: |
| Cold complex generation | 9.429 ms | 8.407 ms |
| Warm cached lookup, mean of 10,000 | 1.685 µs | 1.120 µs |
| Feature realization | 3.153 ms | 1.683 ms |
| Grading + hydro sample, mean of 16,384 | 4.374 µs | 4.203 µs |
| Points / directed reaches | 54 / 47 | 55 / 48 |
| Feature slots / hydraulic nodes | 48 / 394 | 50 / 405 |
| Maximum local hydro contributors observed | 10 | 11 |
| Plan + proposals, capacity estimate | 29,184 B | 29,396 B |
| Hydro nodes, shallow capacity estimate | 165,888 B | 173,568 B |
| Fine terrain cells generated | 0 | 0 |

Each cold build retained 25 values across 10 HCSG stores, including the 16
basin proposals, one regional cell, one resolved complex and seeded/derived
universals. These are stored-value counts, not a measured number of dependency
edges. Timing is a single diagnostic run per seed in this Linux container's
development/test build on an AMD EPYC 9V74 host exposing five CPU cores to the
container; it is not a hardware-normalized benchmark. Warm timing
measures cached HCSG retrieval, not regeneration. Sample timing includes local
grade selection and contributor-count instrumentation over a uniform coarse
grid, and is not a GPU mesh or player-frame measurement. Memory figures exclude
allocator/index overhead and are not process RSS or a bound on streaming memory.

## Remaining acceptance gaps

- This is a bounded drainage grammar, not a complete hydrological watershed
  divide solver. Candidate expansion and routing are deliberately limited;
  large-scale geomorphic plausibility needs more seeds and player-route review.
- Worldwide routing is absent. A complex drains internally, and an allocation
  layout with no feasible interior lake returns an explicit empty plan. No
  neighboring resolved complex is requested as a fallback.
- Topology and sampling determinism have automated coverage; full streaming
  eviction video, moving player-height routes, collision/wading/swimming and
  Discovery performance still require the common rendered validation.
- Channels narrower than a coarse mesh pitch remain a sampling limitation.
  Wide valley grading remains visible with water hidden, but a coarse height
  or water overview cannot prove a navigable fine collision corridor.
- The island restores original terrain within an authored mask. Its detailed
  outline depends on upstream relief; it is not guaranteed to preserve a
  particular preselected ridge under every seed/configuration.
- CPU cold/warm timing, retained bytes, dependency counts and GPU/streaming
  measurements are recorded centrally; no unmeasured hardware claim is made
  here. In particular, 8 GB unified-memory behavior is not established by tests.
