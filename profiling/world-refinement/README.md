# World model refinement

This independent refinement builds on [#1698](https://github.com/ramate-io/maybraid/pull/1698). It retains sharp regional crests, quieter plains and sparse small features while avoiding altitude-amplified spires. Rivers now separate the broad valley from the wet centerline: successive asymmetric channel bends use accumulated catchment width, local hydraulic slope and surveyed room on the graded valley floor. Large lakes retain the less-lobed shoreline with inlet shelves and an interior trough. River shoulders rise away from their floors, preserving distant ridges instead of compounding broad flat cuts. Water presentation remains separate in [#1699](https://github.com/ramate-io/maybraid/pull/1699).

- [Channel measurements](channel-metrics.md): matched eight-seed diagnostics, channel-scale turns, valley separation and composed wet-bed checks.
- [Channel visual review](meanders-visual-review.md): matched ordinary and stronger-response views, route relocation controls and four-seed maps.
- [Channel implementation](meanders-drainage.md): local bank fitting, sampling limits, and remaining routing constraints.
- [Terrain and lake visual review](visual-review.md): the preceding ridge/bathymetry refinement and its four-seed maps.
- [Regional balance](regional-balance.md): curved sharp crests, landform-specific local detail, and sparse feature occupancy.
- [Previous drainage balance](drainage-balance.md): historical route mobility, terrain-following grades, varied lake depths and pocket-water preservation.
- [First #1700 presentation](presentation-1700.md): historical views before the balance correction. The earlier [regional](regional.md) and [drainage](drainage.md) reports describe that iteration.

## Validation

The channel-refinement suite passed **291 tests** with no failures:

```sh
cargo test --locked --no-fail-fast -p render-item -p terrain-stamps -p terrain-watersheds -p terrain-shaders -p durham -p durham-playground
cargo check --locked -p maybraid-world
cargo build --locked -p durham-playground
```

The full world check and playground build also passed. Regressions cover exterior identity, legacy parity, altitude-independent detail, curved-crest continuity, sparse feature selection, bounded routing queries, elevation-preserving simplification, downhill grades, exact wet connections, dry-ridge preservation, and pocket-water correction conflicts. New checks cover width-scaled bends, local bank availability, lake-neck protection, eight-seed channel contracts, 24 actual composed wet-bed probes, and independence of broad valley grading from the channel centerline. See the [current test log](channel-validation.txt).

Fixed seeds **42, 71, 127 and 256** receive production-evaluator diagnostics and regional maps. Representative actual meshes provide closer views; coarse maps omit Jersey leaves and small pocket water. Four selected cases are not statistical coverage.

For seed 42, the crest diagnostic retains 457.9 m of local relief, between the first #1700 version's 325.5 m and #1698's exaggerated 1499.5 m. Across the four seeds, sampled lake depth quantiles span approximately 3–7 m at q10, 91–101 m at q50 and 191–217 m at q90. Inlet shelves have contiguous shallow probe sequences. These bounded samples support varied bathymetry; the visual review assesses its spatial arrangement. Actual composed-world probes also retain the seed-256 summit at 1375.2 m and shoulder at 662.4 m, compared with −294.5 m and −225.8 m in published #1700. Regional-only relief statistics had hidden that drainage-induced loss.

## Cost and scope limits

Three quiet development-build runs compare the preceding commit `442fbb23` with this channel refinement on the same VM. Median cold basin planning rises from **52.9–58.6 ms to 79.0–98.1 ms**. Grade/hydrology sampling falls from **12.8–15.1 µs to 8.7–12.4 µs**: the separate coarse valley and adaptive channel sampling retain fewer hydraulic nodes (924–1072 versus 1368–1409). Warm cached lookups stay around 1.2 µs. Estimated retained plan/proposal capacity rises from 52–53 KB to 62–66 KB, including the new valley and bend vectors. These are bounded CPU diagnostics, not gameplay frame-time or hardware GPU measurements. [All three runs and seeds](channel-performance.csv).

This remains a bounded procedural landscape grammar, not erosion simulation. Regional geography repeats a broad allocation structure, and a lower authored crest lift does not guarantee a geographic pass after other terrain is composed. Protected wet connections can still cut narrow necks. The current review records remaining straight reaches, material noise and finite-capture limits rather than treating smoother geometry or higher variance alone as acceptance.
