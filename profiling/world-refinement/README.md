# World model refinement

This independent refinement builds on [#1698](https://github.com/ramate-io/maybraid/pull/1698). It addresses exaggerated local spires, abrupt regional transitions, angular routes and visibly authored lake lobes. Water presentation is a separate branch and PR.

- [Regional diagnosis and measurements](regional.md): datum-relative Jersey detail, bounded displacement, diminishing high-frequency slope contribution and overlapping regional shoulders.
- [Drainage implementation and costs](drainage.md): terrain-guided smooth routes, dry floodplain shoulders, bounded route simplification and surveyed terrain-relative lake basins.
- [Rendered and coarse before/after review](visual-review.md): exact scenes, source provenance and remaining visual limits.

## Validation

The final coordinated suite passed **268 tests** with no failures:

```sh
cargo test --locked --no-fail-fast -p render-item -p terrain-stamps -p terrain-watersheds -p terrain-shaders -p durham -p durham-playground
cargo check --locked -p maybraid-world
cargo build --locked -p durham-playground
```

The full world check and playground build passed. Tests include exterior identity, legacy parity, altitude-independent massif detail, bounded planning queries, route deviation, exact wet connections, actual regional lake connectivity, cache reconstruction and no fine-terrain generation during coarse planning. The [test log](basin-tests-final.txt) and three-seed diagnostic logs are included.

In the sampled seed-42 crest, P95 slope changes from 80.6° to 34.5° while retaining 325.5 m of local height range. Actual regional lake diagnostics measure connected components of 40.4–41.9 km² and long-axis spans of 10.6–12.6 km across seeds 42, 71 and 127. These are bounded samples, not global guarantees.

## Cost and scope limits

The richer routing and wider grading cost more than #1698: quiet development-build median cold planning is about 43–44 ms versus 8.4–9.4 ms, and grade/hydrology sampling is 8.6–11.2 µs versus about 4.3 µs. Route simplification reduces the first refinement's node count by 40–50%, but does not restore baseline sampling cost. Warm cached lookups remain around 1.2 µs. Full ranges and the observed outlier are recorded in the drainage report.

This remains a bounded procedural drainage grammar. Broad basin shapes, straight reaches and repeated allocation structure remain; it is not an erosion simulation. Regional crests do not connect across arbitrary owning allocations. Coarse lake connectivity excludes Jersey detail, while actual renders inspect representative final meshes. Hardware GPU, sustained traversal and low-memory performance remain unmeasured by the software-renderer captures.
