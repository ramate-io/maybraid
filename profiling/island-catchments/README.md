# Drainage on existing islands

These comparisons start from [#1707](https://github.com/ramate-io/maybraid/pull/1707). The planner surveys land left above the water after grading the parent lake bed. It rejects components connected to the mainland, including diagonal land bridges, at both survey resolutions. Small or flat islands can remain dry.

## Seed 71 · Headwater pond

The central network has seven reaches totalling 1.85 km. Its highest source is 45 m above the inland sea. A pond on the western arm spills into the stream. A separate catchment to the east drains toward the same coast. The map spans 2.16 km.

[Seed 71 drainage map before and after](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/island-catchments/seed-71-map.png)

[Seed 71 view toward the coast](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/island-catchments/seed-71.jpg)

## Seed 1 · Steeper tributaries

This network has eight reaches totalling 1.91 km and 84 m of relief from the highest source to the water. The map spans 1.49 km. The open cove on the right of the game frame is a useful regression case. A low tributary originally crossed it 22 m above the water. Rejecting arms that require more fill than the source incision leaves that runoff at the receiving junction. The short eastern arms still look fairly parallel. The survey uses eight neighboring directions and the curves retain some of that alignment.

[Seed 1 drainage map before and after](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/island-catchments/seed-1-map.png)

[Seed 1 view inland from the mouth](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/island-catchments/seed-1.jpg)

## What changed

Each outlet receives a tree of tributaries. The planner accumulates runoff, shares junctions, fits the profile with the mainland solver and anchors the mouth at the parent surface. Pond candidates also need a surrounding rim and a sufficiently long spillway. Stream banks and bed carving apply after restoring the parent bed. The island network can replace its receiving lake's water locally without double counting island rainfall in the regional graph.

The survey runs on hierarchical lake groups spanning at least 6 km. It examines up to eight enclosed components of at least 0.35 km², with a 200-cell cap on the long axis of the coarse survey and 72 on the fine survey. Each lake has a budget of 32 reaches and each outlet can use up to nine. Narrow land bridges below sampling resolution can be missed. There is one level of island drainage.

| Seed | Existing channel paths | Island outlets | Island reaches | Junctions | Headwater ponds |
| --- | ---: | ---: | ---: | ---: | ---: |
| [71](seed-71.csv) | 219 | 10 | 32 | 11 | 5 |
| [1](seed-1.csv) | 546 | 6 | 19 | 6 | 0 |
| 42 | 216 | 0 | 0 | 0 | 0 |
| 127 | 219 | 0 | 0 | 0 | 0 |
| 256 | 218 | 0 | 0 | 0 | 0 |

The table counts the graphs exported for each regional survey. All five original basin point files, reach files and graph SVGs matched byte for byte. The linked CSVs give planned station coordinates and levels in metres, contributing area in square metres and the source pond's major radius where present. The streaming test samples the realized bed and resting water at vertices and midpoints on seeds 71 and 1, allowing 2 cm of error. Wave animation is outside this check.

### Shoreline checks

The parent lake level stays fixed, but the new banks and stream mouths can move the local shoreline. In the two close-up maps above, 2 of 78,343 previously wet pixels on seed 71 and 16 of 68,418 on seed 1 became dry beside the outlets. The networks added 2,431 and 2,076 wet pixels respectively. These counts use the uncompressed wet maps, where water has blue greater than or equal to green. They describe the coarse maps only.

### Generation cost

Three paired runs per active seed of the 40-pixel regional overview below took an extra 0.58 user CPU seconds on seed 71 and 0.32 on seed 1 at the median of the paired differences. The individual differences ranged from 0.07 to 0.89 seconds. These are debug builds under concurrent load. The command includes planning, sampling and export. Frame time and release build cost remain unmeasured.

## Reproduce

Run from the repository root on both revisions with a display available for capture. The wet maps show coarse hydrology and omit local terrain detail and shader effects. In particular, fine terrain opens a cove on seed 1 that the coarse map misses. The far edge of the rendered terrain patch is visible against the sky. The paired game frames use the same poses, time and grid of 64 terrain meshes.

```sh
for seed in 71 1 42 127 256; do
  cargo run -p durham-playground -- overview --drainage --seed "$seed" \
    --center 81920 81920 --extent 163840 --pixels 40 --output "captures/region-$seed"
done
cargo run -p durham-playground -- overview --drainage --seed 71 \
  --center 102615 92650 --extent 2160 --pixels 432 --output captures/map-71
cargo run -p durham-playground -- overview --drainage --seed 1 \
  --center 50030 37000 --extent 1490 --pixels 400 --output captures/map-1
cargo run -p durham-playground -- capture --width 960 --height 540 --res2 5 \
  --warmup-seconds 6 --timeout-seconds 620 --output captures/seed-71 --time 2 \
  --seed 71 --cell-size 288 --radius 4 --camera 102300 -32 93280 --target 102320 -543 92645
cargo run -p durham-playground -- capture --width 960 --height 540 --res2 5 \
  --warmup-seconds 6 --timeout-seconds 620 --output captures/seed-1 --time 2 \
  --seed 1 --cell-size 220 --radius 4 --camera 49750 15 36620 --target 50030 -386 37000
```
