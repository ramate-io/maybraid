# River landscapes

These comparisons use the #1700 channel baseline at `b75e3116b` and the stack through river landscapes. See the [rendered scenes and eight regional map comparisons](visual-review.md) for what the changes look like in context.

[An isolated water remnant beside a meandering tributary on seed 127](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/seed127-16780.png)

The green maps use the production overview command with drainage enabled. Each panel is 512 pixels square. The same coordinates, extent and depth scale are used on both sides. These detail views were chosen after measuring the routes, so they show specific examples and failure cases. Only the rendered scenes include the water shader and fine terrain.

| Seed | Centre X, Z in metres | Width | What to look for |
| --- | --- | --- | --- |
| [127](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/seed127-16780.png) | 16780, 6630 | 1730 m | A winding headwater with isolated side water. The blunt start remains obvious. |
| [42](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/seed42-15000.png) | 15000, 3340 | 1820 m | The former bend is small enough to disappear at regional resolution. |
| [256](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/seed256-26000.png) | 26000, 14000 | 3300 m | Stronger lateral turns around a diagonal trunk. The crossing is still a problem. |
| [256](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/seed256-34800.png) | 34800, 12400 | 2050 m | A second wet route splits and rejoins the main channel. Uneven knot spacing makes one corner angular. |

## What changed

- #1701 varies the floodplain through confined and open stretches. Adjacent bends share lateral offsets and tangents. Subdivision reuses cached error estimates and the broad grade reuses its nearest-point calculation.
- #1702 uses signed curvature and downstream distance to shape dry banks and shift deeper water toward the outside of a bend. Riffles and scour vary along the channel. The section fades at the endpoints and limits shelf cuts on cliffs.
- This step varies the number of springs with relief while preserving catchment area. Outlet scoring accounts for uphill cuts, near reversals, crossings of accepted chords and intermediate sinks. Tributaries turn toward the receiving flow, while inlets sample the lake contour for a lower sill. Longitudinal turns occur on a bend flank to avoid a cusp at the apex.
- Former channels and benches follow selected gentle bends. The planner admits up to two per reach, rejecting candidates near other reaches, lakes or the support boundary. A nearly level small remnant can hold isolated water. A larger or steeper reach can support a connected branch. These are deterministic landforms inferred from the current course. No time-stepped erosion or sediment transport is simulated.

## Measurements

[Per-reach data](measurements.csv) cover 407 final courses across seeds 42, 71, 127, 256, 7, 19, 314 and 4096. All 382 previous source keys remain, with 25 new courses. Eight source keys change destination. For a like-for-like comparison, join to the [earlier measurements](../world-refinement/channel-after-metrics.csv) by seed and key, retain identical destination keys and use the earlier hydraulic slope class. Widths in the floor columns are half-widths. A loop counts a permitted longitudinal excursion in the curve model. The number of visible horseshoes can differ.

| Median for 251 matched gentle courses | #1700 | River landscapes |
| --- | ---: | ---: |
| Channel length / endpoint distance | 1.02930 | 1.04842 |
| Channel length / valley length | 1.00532 | 1.00814 |
| Largest authored lateral amplitude | 93.0 m | 105.6 m |
| Bends at 250 m spacing | 4 | 4 |

The channel-to-valley ratio increased by more than 0.01 on 85 gentle courses and fell by more than 0.01 on nine. Its median stayed at 1.0 on the 98 matched steep courses. The change is concentrated in some valleys. Straight high-walled corridors are still common. The [measurement definitions](../world-refinement/channel-metrics.md) describe the survey method and its limits.

[Twenty-four bend probes](channel-wet.csv) in composed terrain had at least 6.63 m of water. [Side-water probes](side-water.csv) found 14 wet segment midpoints in three separate remnants and six on one connected branch. These counts describe the selected eight seeds. Both classes are deliberately sparse.

## Checks and limitations

All 308 tests passed across the six packages below, with seven ignored. The playground build and the complete world dependency check passed. The [generation timings](performance.csv) are development-build CPU measurements. They include no GPU or streaming benchmark.

```sh
cargo test --locked --no-fail-fast -p render-item -p terrain-stamps -p terrain-watersheds -p terrain-shaders -p durham -p durham-playground
cargo check --locked -p maybraid-world
cargo build --locked -p durham-playground
target/debug/durham-playground overview --output /tmp/river-127 --seed 127 --center 16780 6630 --extent 1730 --pixels 512 --drainage
```

All measured main channels keep their shared endpoint levels, have nonascending stored grades within 1 mm and pass the within-reach self-intersection check. Crossings between different reaches can still occur after routing, including away from shared junctions. Outlet penalties operate on valley chords. They cannot guarantee a planar network. Local hydraulic surface blending, especially at overlaps, requires a separate downhill audit. The comparison here holds nominal wet width constant within each reach.

Across three runs on four seeds, the median cold plan took 105 ms against [92 ms on #1700](performance-1700.csv). Median feature realization rose from 2.08 ms to 15.35 ms as historical branches added repeated proximity checks. Median terrain and water sampling rose from 10.27 to 11.94 µs per query. Warm lookup stayed near 1.2 µs. These timings use the same local diagnostic with rendering idle. They are sensitive to build profile and scheduling.
