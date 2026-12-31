# A variable passage through river deposits

The checkpoint is [#1709 after #1716](https://github.com/ramate-io/maybraid/commit/0664d67a9cffef06ae0fb2954c46dffe8daf2004). It tapered the deposit to zero over a fixed interval on each side of the channel. Stronger deposits made this boundary easier to see.

Here the full bed receives sediment. At a given station, a seeded width and lateral offset define a smaller passage. The offset favours the outside of bends. Each side grades back into the surrounding bed. The clearance step follows deposit and bar composition, so the passage remains wet through overlaps. The surveyed centre stays inside it. The drainage graph, hydraulic levels, optional bar selection and water shader are unchanged.

## Measuring the cutoff

[Two reaches shown at the checkpoint and with the variable passage](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-throughflow/banks.png)

For each of 41 positions on a straight path segment, sample the composed ground and resting water every metre along the perpendicular. The first dry sample on each side marks the bank of the central open water. A strip is a range of offsets no more than 4 m wide. A run is the distance from the first to the last consecutive station inside one such strip. Peak count allows gaps and takes the most stations in any one strip.

| Planned width | Side | Longest run, before → after | Peak count out of 41, before → after |
|---|---|---:|---:|
| 271 m | + | 182.5 → 50.7 m | 37 → 13 |
| 271 m | − | 71.0 → 71.0 m | 15 → 15 |
| 97 m | + | 28.7 → 28.7 m | 15 → 15 |
| 97 m | − | 21.5 → 17.9 m | 15 → 15 |

The wide reach pinches noticeably. Its opposite bank still has a smooth stretch. Median distance between the first dry samples fell from 117 to 96 m on the wide reach and held at 68 m on the smaller one. All 82 centre samples retained at least 3 m of resting depth. The bed flattens at this minimum on 24 of 41 wide-reach samples and 8 of 41 smaller-reach samples (within 1 mm). This is a local terrain check. It does not measure water displacement, boat clearance or total channel length at world scale.

[Station readings](stations.csv) · [Summary by bank](banks.csv)

Both transects use seed 71. The positive side follows the anticlockwise perpendicular in the XZ plane.

| Reach | Start (x, z) | End (x, z) | Sample each side |
|---|---|---|---:|
| 9386689295365833728 | 44976.62, 65061.324 | 45178.906, 65047.38 | 155 m |
| 13083441917682609152 | 45573.89, 63958.68 | 45602.77, 64099.27 | 60 m |

## Regional check

The [12-seed survey](paired.csv) matched 20,268 stations over 14,623 km. Weighted by length, 24.98% narrowed by more than 5% and 0.40% widened by more than 5%. The average change was −3.21 m. The median absolute change was below 1 cm. Channels starting below 20 m wide changed little on average (−0.20 m).

The [coarse survey](regional.csv) also compares within-reach variation. On 832 eligible reaches, the median spread rose from 38% to 52%. Spread is the difference between 90th and 10th percentile interior widths divided by median interior width. The survey excludes lake interiors and uses a binary search for the shoreline, so it may skip isolated dry patches. Use the metre-spaced samples above to judge the central opening.

To reproduce the regional scan, run the following at each revision. Compare the two outputs with the existing [regional](../terrain-next/compare.py) and [paired](../terrain-next/paired.py) scripts.

```sh
cargo test --locked -p durham --lib river_scale::river_scale -- --ignored --nocapture --test-threads=1
```

## Matched renders

Each pair places the checkpoint above the revision. Durham captured both at 960 × 540 with radius 3, res2 5 and shader time 2 s. Vertex counts cover the whole captured scene. The junction has 60 meshes at the checkpoint and 61 in the revision, with 36 terrain meshes in both. Its smaller branches are less distinct at this distance. These counts do not isolate terrain cost.

| View | Seed | Cell size | Camera | Target | Vertices, before → after |
|---|---:|---:|---|---|---:|
| [Wide bend](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-throughflow/trunk.jpg) | 71 | 290 | 44950, 530, 65250 | 44960, -378, 65025 | 223,448 → 242,311 |
| [Overhead](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-throughflow/plan.jpg) | 71 | 300 | 45520, 560, 64010 | 45580, -378, 64025 | 104,084 → 112,236 |
| [Cliff bank](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-throughflow/bar.jpg) | 71 | 195 | 45600, -276, 63881 | 45721, -374, 64148 | 69,745 → 72,519 |
| [Junction](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-throughflow/junction.jpg) | 71 | 445 | 45460, 420, 64235 | 45620, -380, 64725 | 274,771 → 307,358 |
| [Creek](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-throughflow/tributary.jpg) | 42 | 160 | 5480, 48, 38280 | 5720, -108, 38440 | 64,908 → 66,292 |

The oblique view below shows projections breaking up the right bank. The straight dark ledge opposite is present in both renders. The seed 42 creek still follows the same straight alignment.

[Looking along the seed 71 reach, checkpoint above revision](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-throughflow/bar.jpg)
