# World model refinement

This independent refinement builds on [#1698](https://github.com/ramate-io/maybraid/pull/1698). It retains sharp regional crests, quieter plains and sparse small features while avoiding altitude-amplified spires. Rivers follow local terrain and preserve surveyed elevation changes. Large lakes retain the less-lobed shoreline with inlet shelves and an interior trough. River shoulders rise away from their floors, preserving distant ridges instead of compounding broad flat cuts. Water presentation remains separate in [#1699](https://github.com/ramate-io/maybraid/pull/1699).

- [Current visual review](visual-review.md): matched four-seed maps, representative rendered views, and realism/exploration limits.
- [Regional balance](regional-balance.md): curved sharp crests, landform-specific local detail, and sparse feature occupancy.
- [Drainage balance](drainage-balance.md): local route mobility, terrain-following grades, varied lake depths and pocket-water preservation.
- [First #1700 presentation](presentation-1700.md): historical views before the balance correction. The earlier [regional](regional.md) and [drainage](drainage.md) reports describe that iteration.

## Validation

The final coordinated suite passed **282 tests** with no failures:

```sh
cargo test --locked --no-fail-fast -p render-item -p terrain-stamps -p terrain-watersheds -p terrain-shaders -p durham -p durham-playground
cargo check --locked -p maybraid-world
cargo build --locked -p durham-playground
```

The full world check and playground build passed. Regressions cover exterior identity, legacy parity, altitude-independent detail, curved-crest continuity, sparse feature selection, bounded routing queries, elevation-preserving simplification, downhill grades, exact wet connections, dry-ridge preservation, and pocket-water correction conflicts. See the [test log](drainage-balance-tests.txt).

Fixed seeds **42, 71, 127 and 256** receive production-evaluator diagnostics and regional maps. Representative actual meshes provide closer views; coarse maps omit Jersey leaves and small pocket water. Four selected cases are not statistical coverage.

For seed 42, the crest diagnostic retains 457.9 m of local relief, between the first #1700 version's 325.5 m and #1698's exaggerated 1499.5 m. Across the four seeds, sampled lake depth quantiles span approximately 3–7 m at q10, 91–101 m at q50 and 191–217 m at q90. Inlet shelves have contiguous shallow probe sequences. These bounded samples support varied bathymetry; the visual review assesses its spatial arrangement. Actual composed-world probes also retain the seed-256 summit at 1375.2 m and shoulder at 662.4 m, compared with −294.5 m and −225.8 m in published #1700. Regional-only relief statistics had hidden that drainage-induced loss.

## Cost and scope limits

Three quiet development-build runs put median cold basin planning at 53.0–65.2 ms and grade/hydrology sampling at 13.1–16.6 microseconds. The first #1700 version measured about 43–44 ms and 8.6–11.2 microseconds; #1698 measured 8.4–9.4 ms and about 4.3 microseconds. Preserving meaningful river profiles retains more hydraulic nodes (1368–1409 in these cases). Warm cached lookups remain around 1.2 microseconds. Full ranges and outliers are in the drainage report. These CPU diagnostics are not gameplay frame-time or hardware GPU measurements.

This remains a bounded procedural landscape grammar, not erosion simulation. Regional geography repeats a broad allocation structure, and a lower authored crest lift does not guarantee a geographic pass after other terrain is composed. Protected wet connections can still cut narrow necks. The current review records remaining straight reaches, material noise and finite-capture limits rather than treating smoother geometry or higher variance alone as acceptance.
