# Riverbank detail

[The #1719 checkpoint](https://github.com/ramate-io/maybraid/commit/4d133f8d313cc65a0040df43f49d5e1abce24db1) supplies the same amount of short-scale noise to each side. The revision gives each bank its own seeded sequence of smoother and rougher stretches. The sequence follows distance along the entire reach. Adding a collinear path vertex does not restart it.

The field varies from 0.15× to 1.85×. Control points are three planned channel widths apart, with a minimum spacing of 100 m. The mix returns to 1× at the centreline and reach endpoints. It affects the finer layers of river deposits, keeping the broad shelf layer, metre-scale relief cap and protected wet passage. Quieter stretches also reduce exposed gravel. The dry bank's upper bound stays unchanged. Lake deposits retain the original detail setting.

## Reading the result

[Bank gains along a seed 71 river and relief at one bend](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/bank-mix/variation.png)

The plot shows the requested detail at each outer bank. The two maps below it show the measured ground relative to resting water. Sediment supply, depth and clearance limit how much of the input signal appears at the surface. For example, the rougher side of the wide bend changes less than its multiplier suggests.

| Seed 71 view | Side | Mean detail | Short-scale relief before → after |
|---|---|---:|---:|
| Wide bend | + | 1.44× | 0.354 → 0.363 m |
| Wide bend | − | 0.17× | 0.381 → 0.226 m |
| Smaller river | + | 0.67× | 0.409 → 0.277 m |
| Smaller river | − | 0.20× | 0.525 → 0.208 m |

The [local measurements](measurements.csv) use the same [41 cross sections per segment](../river-throughflow/#measuring-the-cutoff) as #1719. Sample every metre transversely, between 20% and 90% of the local half width on each side. For each offset, take the mean absolute second difference of bed height relative to water along the reach. This measures changes in slope while excluding a constant grade. Station spacing is 5.07 m at the bend and 3.59 m on the smaller river, so compare each row against its own checkpoint. Both segments retained at least 3 m of resting depth at all sampled centre points.

The [12-seed regional survey](regional.csv) gave a length-weighted median width of 27.6 m, up from 27.5 m. Across [20,272 matched stations](paired.csv), the mean change was +0.23 m. This coarse scan can skip islands. See the [survey method](../river-throughflow/#regional-check).

## Matched captures

Durham rendered the same views at 960 × 540, res2 5, radius 3 and shader time 2 s. Each comparison puts #1719 above the revision. The rough seed 42 reach was selected for high detail on both sides. The two lake images were rendered separately for both versions and compared byte for byte. Parallel white streaks appear in both versions of the lake views.

| View | Seed | Cell size | Camera | Target | Vertices, before → after |
|---|---:|---:|---|---|---:|
| [Wide bend](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/bank-mix/trunk.jpg) | 71 | 290 | 44950, 530, 65250 | 44960, -378, 65025 | 242,311 → 235,492 |
| [Overhead](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/bank-mix/plan.jpg) | 71 | 300 | 45520, 560, 64010 | 45580, -378, 64025 | 112,236 → 110,671 |
| [Cliff bank](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/bank-mix/bar.jpg) | 71 | 195 | 45600, -276, 63881 | 45721, -374, 64148 | 72,519 → 72,804 |
| [Waterline](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/bank-mix/shoal.jpg) | 71 | 185 | 44861, -262, 64985 | 45065, -387, 65136 | 127,659 → 126,864 |
| [Rough banks](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/bank-mix/rough.jpg) | 42 | 180 | 30040, 205, 29296 | 29854, 25, 29417 | 56,269 → 56,727 |
| [Lake beach](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/bank-mix/lake.jpg) | 71 | 180 | 100247, -492, 85837 | 100108, -556, 85628 | 57,999 → 57,999 |
| [Inlet](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/bank-mix/cove.jpg) | 1 | 180 | 33923, 295, 4215 | 34154, 194, 4373 | 129,001 → 129,001 |

### River with two rough banks

[Seed 42 comparison](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/bank-mix/rough.jpg)

### River with quieter margins

[Seed 71 comparison](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/bank-mix/plan.jpg)

### Lake beach

[Seed 71 lake control](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/bank-mix/lake.jpg)
