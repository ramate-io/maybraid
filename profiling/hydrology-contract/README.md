# River junctions and downhill water

The [previous audit](../river-widths/README.md#where-water-rises) found 250 rises over 2 cm in 10,093 exposed pairs. Every reversal involved overlapping reaches. The new planner settles river connections before it assigns the final elevations and catchment areas. At the old seed 42 crossing, water now drops 2.7 mm between the two historical coordinates. The old rise was 48.49 m. The tributary now joins the receiving river upstream of those coordinates.

[The former crossing on seed 42 becomes a confluence](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/hydrology-contract/seed42-24482.png)

## What the planner enforces

1. Starting at the outlet, reserve a corridor around each receiving channel. A conflicting tributary can split the receiver into two reaches with one shared junction. A crowded site can drain to an existing node instead. An inundated or enclosed source can contribute its area and incoming streams to a connected node.
2. Solve node levels downstream to upstream. Accumulate rainfall area in the opposite order and allocate widths within the reservation. Simplified paths and meanders must still fit. Only a shared junction or a common level inside one lake permits overlapping river corridors. The planner checks entire segments between stations.
3. At runtime, the water sampler follows the nearest channel and its locally connected segments. Weights taper toward other centerlines. A basin identity alone cannot connect two rivers. Side channels use explicit endpoint identities, and isolated oxbows have their own water levels.
4. Where the final profile contains a pronounced grade break supported by the ground survey, the planner records both lips, axis, width and runout. The [RFC 127 waterfall stamp](../../rfc/rfc-000-000-127-marazion-watersheds/README.md#325-waterfall-stamp) widens the downstream cut. The renderer uses the same site to strengthen current and turbulence while preserving the resting surface.

## Eight production seeds

The [per-seed results](coverage.csv) cover the 40.96 km square with its minimum corner at XZ (0, 0), using seeds 42, 71, 127, 256, 7, 19, 314 and 4096. The 432 reaches include 47 new junctions formed by splitting receivers and retain 866 authored bends. Each outlet accounts for the complete survey area to within floating-point tolerance.

| Check | Intervals or pairs | Rises |
| --- | ---: | ---: |
| Stored channel intervals | 9,448 | 0 |
| Original short-pair method on exposed water | 10,575 | 0 |
| Exposed segment endpoint pairs | 8,734 | 0 |
| Pairs touching lakes or mouths, both methods | 2,001 | 0 |

All 21,309 runtime pairs returned a resting surface. The runtime tolerance is 2 cm. Exact vertex checks compare against the stored level. The largest difference from the interpolated plan at any sample was 2.03 cm on seed 256. That measures absolute level error at one location, separately from the downstream change between two locations. These are centerline checks. They do not certify every lateral point, animated wave crest, or pool bed. Routing changes move the sample locations between versions.

All 53 oxbow and 96 connected branch probes remained wet after terrain composition, with a minimum depth of 2.5 m. The test also checks the start, midpoint and end of each branch segment against its assigned water level and direction.

## Map review

Each pair uses the same center, extent and 512 × 512 sampling on both builds. Left is [#1704](https://github.com/ramate-io/maybraid/pull/1704). Right is the revised plan. The overview samples coarse hydraulics and terrain without the water material.

| View | XZ center and width in metres | What changed |
| --- | --- | --- |
| [Seed 42](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/hydrology-contract/seed42-24482.png) | (24482, 3264), 1300 | The tributary ends at the receiver. The junction is still quite angular. |
| [Seed 256](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/hydrology-contract/seed256-26000.png) | (26000, 14000), 3300 | The larger river now joins a different receiver outside this frame. The winding stream remains. |
| [Seed 127](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/hydrology-contract/seed127-16780.png) | (16780, 6630), 1730 | The former oxbow is absent here. |
| [Seed 256](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/hydrology-contract/seed256-34800.png) | (34800, 12400), 2050 | This former branch is gone. Other bends retain connected side channels. |
| [Seed 314](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/hydrology-contract/seed314-27150.png) | (27150, 6070), 1570 | A new branch splits off and rejoins the parent river. |

The white box marks the [seed 256 close-up](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/hydrology-contract/seed256-26000.png). Orange traces the same upstream reach key in each export. Dots mark downstream endpoints. The new route joins another receiver near the upper right. Lake interiors contain several flat links that share one level. The diagram shows the graph centerlines, with stroke widths exaggerated for visibility.

[The rerouted river and winding stream across seed 256](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/hydrology-contract/seed256-network.png)

[A new side channel on seed 314](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/hydrology-contract/seed314-27150.png)

## Cascade review

Two sites passed the grade, terrain support and spacing checks. Seed 127 drops 147 m over about 162 m. Seed 4096 drops 345 m over about 628 m. Both remain sloping cascades. The comparison below shows the modest change in bank shape and turbulence at the foot of the longer descent. The flow still looks quite straight. The renderer does not generate a detached falling sheet or airborne spray.

[Matched Durham render of the seed 4096 cascade](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/hydrology-contract/seed4096-cascade.png)

The renderer used software Vulkan. Both captures used the same camera and shader time. The cascade and the first four map pairs were captured before the final smoothing pass on side-channel interiors. That pass affects other locations. The seed 314 map includes the smoothing pass.

## Reproduction

Run the following from the repository root with the workspace toolchain.

```sh
cargo test --locked -p terrain-watersheds -p durham --lib -- evaluated_channel_surfaces_report_downhillness realized_side_water_survives_terrain_composition drainage_conserves_catchment --nocapture
cargo run --locked -p durham-playground -- overview --output /tmp/junction --seed 42 --center 24482 3264 --extent 1300 --pixels 512 --drainage
cargo run --locked -p durham-playground -- capture --output /tmp/cascade --seed 4096 --camera 4760 246 37040 --target 5350 -90 37515 --time 2 --cell-size 320 --res2 5 --radius 4 --width 896 --height 504 --warmup-seconds 8 --timeout-seconds 480
```
