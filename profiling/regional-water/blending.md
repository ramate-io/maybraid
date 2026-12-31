# Joined hydraulic correction — issue #1692

The implementation keeps the authored `HydroNode` authoritative and adds local policies for connected lake bowls and reaches. It does not create another terrain grid or query the drainage planner while sampling.

## Behavior and compatibility

- A shared `body_key` opts connected nodes into a range-preserving free surface. Smooth occupancy weights vanish when a new footprint enters; difference-form accumulation preserves a common lake level exactly. Separate explicit body keys never average. Unkeyed pocket corridors retain their minimum-level ownership, with the old polynomial's artificial surface depression removed.
- `RimParams.minimum_containment` retains incoming cliffs above the bank target. The wet-side transition reaches the preserved bank continuously at the shore. Existing shelf beaches keep their original symmetric shore recipe.
- `HydroBackfill::ExposedRim` measures a bounded distance to exits from the connected hydraulic union, including reaches. A submerged bowl boundary cannot create an internal rim merely because its own signed distance is small. Detail bands are capped at 64 world units instead of scaling a pocket recipe over kilometers.
- A `ResidualBackfill` elliptical mask restores a spatial fraction of the incoming terrain. Full restoration preserves the original ridge height rather than inventing an island elevation. `reserved_clearance` on channel nodes protects agreed necks and outlets after all residual/noise raises. Clearance fades at the bank and is exact in the channel core.
- Raises compare against one bare bed. Connected terrain uses bounded minimum/maximum composition; existing pocket polynomial smoothing remains in the interior. An optional compact owner envelope fades corrections to identity over the final 4 m of a pocket allocation. Pocket authors retain their nodes instead of silently dropping segments when corrected support calculations exceed the old underestimate.

The local contributor API also supplies resting-surface derivatives and directed reach metadata to #1695. Sloped reach direction comes from endpoint levels regardless of endpoint order; a flat reach needs explicit plan evidence.

## Support and determinism

Index support adds shore warp, rim-outer warp, rim/apron widths and backfill fades as appropriate. Approximate elliptical signed distance requires a conservative aspect-scaled world pad. Connected nodes reserve a 128 m union-query halo; discovery through the owning feature publishes that halo too. The index uses `usize` node IDs instead of wrapping after 65,535 members.

Sampling uses the local indexed nodes. Contributor arithmetic has a stable value/geometry/flow ordering. Surface derivatives evaluate the same captured neighborhood on both sides of the probe, so an adjacent cell's query boundary cannot flatten the derivative. The owner fade is exactly identity on and outside its bounds.

## Reproduction

```sh
cargo test -p terrain-watersheds --test joined_hydrology
cargo test -p terrain-watersheds --lib
cargo run -p terrain-watersheds --example joined_hydrology -- /tmp/joined-hydrology.ppm
```

The example writes an actual production-field diagnostic image and a `.txt` metadata companion, with seed, coordinates, projection, resolution, complex construction time, sample count/time and minimum clearance along the protected route. Its three matched panels show the old rim recipe with water, the revised recipe with water, and the revised dry terrain. This is a CPU field capture, not a rendered-material screenshot.

The regression suite covers exact/near levels, contributor entry, downstream Y junction/inlet/outlet routes, buried and exposed shores, cliff continuity, a residual island with a protected neck/outlet, combined worst-case support, full versus locally gathered complexes in reversed order, and default lake/stream/streams-graph/bog node retention. Existing backfill non-stacking tests remain in the library suite.

## Captured diagnostic

[Matched hydraulic field panels](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/regional-water/captures/seed91-joined-field.png)

Left to right: original rim recipe with water, revised recipe with water, revised bed without water. The inspected final capture preserves a detached island from the incoming synthetic ridge while keeping the main connection and outlet open. Moving the restoration mask inward after the first capture separated this island from the northern shoreline. All panels use the same source terrain and hydraulic geometry; the example evaluates the actual production `HydroNode`/`HydroComplex` fields, not the regional terrain generator or the water material.

The final run sampled 691,200 elevations in 6,927 ms (about 10.0 μs per sample) and constructed both five-node variants in 832 μs; minimum clearance on the protected route was 3.9256 m. Hardware was an AMD EPYC 9V74 Linux container with five exposed CPUs. These are single-run, unoptimized debug timings, not a production performance measurement. Independent repeated capture produced byte-identical PPM pixels. Exact settings are in [the capture metadata](captures/seed91-joined-field.txt).

## Limits and acceptance assessment

The final run passed all 13 joined-hydrology integration tests and 74 watershed unit tests. The existing shore diagnostic passed two tests; one pre-existing ignored test still documents the reach end-cap bed/profile discrepancy. The local numerical regressions implement the issue's hydraulic and support checks. Visual evidence and measured timings should be read alongside the generated metadata and the regional-water review report; compilation alone is not visual acceptance.

The union distance uses 24 directions, at most eight radial intervals and eight bisections per crossing. It can miss a very narrow gap between intervals or overestimate a shoreline distance between directions, suppressing detail. It cannot turn a buried boundary into an exposed one. A conservative inscribed-disc check skips fully submerged searches. This is bounded local work, but caching exposed segments would be a useful optimization if shoreline samples dominate profiles.

Convex blending preserves exact common levels and the tested downhill routes; it is not a general hydraulic solver for arbitrary conflicting input profiles. The basin planner must supply agreed junction levels and downhill reaches. A declared `reserved_clearance` is a channel-core guarantee; banks intentionally taper to shore. Island restoration requires an incoming ridge above the resting level.

The corrected pocket bounds may reveal previously filtered-out nodes. Their existing interior recipes remain unchanged; near the allocation edge the new compact envelope is intentional. More seeds and streamed rendered routes are still needed to judge that change aesthetically. Full playback, mixed-resolution meshing, gameplay swimming/collision, GPU cost and 8 GB device measurements belong to the integrated #1693–#1696 validation and are not established by this field diagnostic.
