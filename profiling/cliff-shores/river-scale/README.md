# River scale and meanders

These comparisons use [7d3cfe0](https://github.com/ramate-io/maybraid/commit/7d3cfe00114d8b582c6a88ff87a387f4c0b3e0e2) as the baseline. Each pair uses the same camera, terrain grid and shader time. The regional surveys use resting water before fine terrain, tessellation or wave displacement.

## Junction on seed 71

[Plan of both approaches](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-scale/plan.png)

The last kilometre of the highlighted tributary previously stayed within 1 cm of a straight chord. The revised centreline departs from its chord by up to 57 m. Both still end at the same junction. A short sequence of collinear vertices can now take a bend while retaining its original elevation stations. Steep gradients, rock walls, lake margins and other rivers can still constrain the route.

[Confluence before and after](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-scale/junction.jpg)

[The original river bar camera before and after](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-scale/bar.jpg)

## Tributary on seed 42

[Headwater before and after](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-scale/tributary.jpg)

[A closer look at the revised creek](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-scale/creek.jpg) shows how the small channel fits the valley floor. Some banks remain angular and the water highlights still repeat in a grid.

## Backfill at fixed channel width and path

[Deposits on the larger river](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-scale/deposits.png)

The two maps use the same revised regional terrain, channel geometry, levels and bank treatments. The left panel sets river sediment supply to zero. The right uses the solved supply. On a 2 m grid in the 900 × 520 m window starting at (44650, 64800), bars expose about 14,200 m² and create another 15,800 m² of raised shallows. In the [600 × 900 m window around the low camera](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-scale/tributary-plan.png), starting at (45280, 63680), those figures are 4,850 m² and 8,970 m². These figures describe two selected sites. Raised shallows require over 10 cm of fill and less than 1 m of remaining water.

The [revised 3D view](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-scale/shoal.jpg) shows the shallows. Small areas of exposed gravel are easier to distinguish in the regional map. The dry strip on the main river leaves a wet channel along the bank. Those secondary channels are gaps in sediment within a single hydraulic reach. They share its surface and flow model.

## Scale survey

| Region side | Median width before → after | At least 200 m wide | Within 1 m of straight over 1 km | Within 5 m |
|---|---:|---:|---:|---:|
| 40.96 km | 122 → 26 m | 11.6 → 0% | 8.2 → 2.5% | 11.2 → 4.6% |
| 81.92 km | 145 → 39 m | 31.1 → 1.5% | 8.2 → 2.9% | 12.6 → 5.4% |
| 163.84 km | 215 → 72 m | 53.5 → 12.0% | 9.1 → 3.4% | 17.2 → 9.1% |
| Pooled | 157 → 49 m | 45.3 → 8.7% | 8.9 → 3.3% | 15.8 → 8.0% |

[Before measurements](before.csv) · [Revised measurements](revised.csv)

The survey uses the drainage complex containing the origin for four seeds in each size class. In increasing order of region size these are (0, 6, 13, 15), (1, 4, 8, 9) and (2, 42, 71, 127). Both surveys include 1,621 reaches. Longer rivers carry more weight. The largest regions contribute about 70% of measured length, so the pooled result depends on the region mix.

Divide each reach into equal intervals up to 750 m long. At each midpoint outside the lake ellipses, probe the water mask on both sides along the local normal. Skip dry centres and rays without a dry endpoint at 1.35 times the planned half-width. Bisect each ray ten times and sum the two offsets. This estimates width across the channel. Multiple water crossings at bars can select different edges. Straightness uses the greatest perpendicular distance from the centreline to the chord across 500 m upstream and downstream. Only measured stations with the entire kilometre on the same reach qualify. Weights are interval lengths.

## Cameras

| Site | Seed | Cell size | Camera | Target |
|---|---:|---:|---|---|
| Confluence | 71 | 445 | 45460, 420, 64235 | 45620, −380, 64725 |
| River bar | 71 | 195 | 45600, −276, 63881 | 45721, −374, 64148 |
| Tributary | 42 | 160 | 5480, 48, 38280 | 5720, −108, 38440 |
| Main river, revised | 71 | 185 | 44861, −262, 64985 | 45065, −387, 65136 |
| Creek, revised | 42 | 160 | 5245, −26, 38457 | 5395, −96, 38469 |

Use the Durham playground capture command with the values above and `--width 960 --height 540 --res2 5 --radius 3 --time 2 --warmup-seconds 6`.
