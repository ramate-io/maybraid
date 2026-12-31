# Adaptive terrain and resting water

The [sampling contract](../../../rfc/rfc-000-000-105-procedural-terrain/adaptive-sampling.md) lets terrain select an extractor and request local detail. The new shots include [the bank and shoreline revision](https://github.com/ramate-io/maybraid/pull/1712). The earlier [river-only extractor](https://github.com/ramate-io/maybraid/pull/1711) is a separate experiment. The #1709 images predate the backfill merge into that branch.

## Matched views

Each link opens a vertical comparison. Counts include every mesh recorded in the scene. The capture waits for stable mesh counts, which can miss late streaming. Counts alone say little about construction time.

| Scene | Reference vertices | Adaptive vertices | What to check |
| --- | ---: | ---: | --- |
| [Creek, seed 42](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/terrain-next/creek.jpg) | 330,908 in #1712 | 64,942 | The upper bank loses most of its sawtooth. The long straight run and dark cut remain. |
| [Lake, seed 71](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/terrain-next/lake.jpg) | 446,756 in #1712 | 57,172 | The shallow edge is similar. Parallel white streaks persist across all three meshes. |
| [Junction, seed 71](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/terrain-next/junction.jpg) | 402,002 before backfill | 277,562 | Narrow channels are visible but the upper right cut looks abrupt. Both hydrology and geometry changed here. |
| [Cove, seed 1](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/terrain-next/cove.jpg) | 281,439 at uniform resolution | 273,585 at mixed resolution | The steep wall in the background appears in both. This comparison isolates the outer resolution change. |

For the creek and lake, compare the second and third panels to isolate extraction. The adaptive lake had 55 meshes against 73 in the reference. The free surface path omits cells without exposed water vertices. This view cannot establish complete water coverage. Equal-pitch edges have a unit test. Mixed pitches retain terrain skirts and have no general stitching guarantee.

Use the Durham playground capture command with the following common options and the rows below. For the second cove capture add `--mixed-lod`. The capture time fixes shader animation.

```shell
cargo run -p durham-playground -- capture --width 960 --height 540 --res2 5 \
  --warmup-seconds 6 --timeout-seconds 920 --time 2 --output creek \
  --seed 42 --cell-size 160 --radius 3 --camera 5480 48 38280 --target 5720 -108 38440
```

| Scene | Seed | Cell size (m) | Radius | Camera | Target |
| --- | ---: | ---: | ---: | --- | --- |
| Creek | 42 | 160 | 3 | 5480 48 38280 | 5720 -108 38440 |
| Lake | 71 | 180 | 3 | 100247 -492 85837 | 100108 -556 85628 |
| Junction | 71 | 445 | 3 | 45460 420 64235 | 45620 -380 64725 |
| Cove | 1 | 180 | 5 | 33923 295 4215 | 34154 194 4373 |

## Construction cost

One local debug run of `cargo test -p durham --lib generated_lake_mesh_diagnostic -- --ignored --nocapture` at the seed 71 lake target. Each row is one generated cell. Elevations count distinct grid probes in one terrain build. Times exclude world generation. The terrain reference ran first. Water times average two builds in alternating order with visual attributes enabled on both paths. The adaptive path can reuse the last hinted grid.

| Cell (m) | Pitch (m) | Adaptive elevation probes | Terrain vertices, CpuShot → adaptive | Terrain ms | Water vertices, CpuShot → adaptive | Water ms |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 160 | 5 | 4,225 | 8,192 → 1,106 | 230 → 214 | 4,096 → 965 | 331 → 264 |
| 320 | 20 | 1,089 | 2,048 → 336 | 65 → 55 | 1,024 → 261 | 95 → 64 |
| 640 | 80 | 289 | 692 → 243 | 15 → 18 | 256 → 50 | 22 → 18 |

The coarsest ground mesh took longer despite fewer vertices. These measurements cover one shore. Dense overlapping hints, cold caches, renderer frame time and release performance still need separate profiling.

## Hydrology survey

The [regional survey](comparison.csv) compares the pre-merge #1709 model with #1712, including the [scale-aware backfill](https://github.com/ramate-io/maybraid/pull/1710). It samples regional fields before meshing. Across 12 seeds, all 1,621 reach paths matched. Of 20,242 [paired stations](paired.csv), the median absolute width change was 2.37 m. About 80% of matched length narrowed by over 5%. This is a substantial shift in width distribution.

Length-weighted median width fell from 48.7 to 35.6 m. Median within-reach spread rose from 17.45% to 31.11%. Spread is (p90 − p10) / median width on reaches with at least 12 interior stations, excluding 2.5 nominal widths near each end. Within 1 km windows, 3.25% of eligible length stayed within 1 m of a straight chord in both runs. Bank variation leaves the underlying path unchanged.

To regenerate the scans, run the same `river_scale` test on both revisions. For the pre-merge baseline, copy the diagnostic module from #1712 into Durham's watershed basin tests and declare it in the test module. Save that run as `before.scan`. From the Rust workspace run the following for the new scan, then run the Python scripts from this directory with both scans here.

```shell
cargo test -p durham --lib river_scale::river_scale -- --ignored --nocapture --test-threads=1 > pr1.scan
python3 compare.py before.scan pr1.scan > comparison.csv
python3 paired.py before.scan pr1.scan > paired.csv
```
