# River bars and lake beaches

The comparison starts from [#1709 at fef6414](https://github.com/ramate-io/maybraid/commit/fef641403379b82415471f5262d30c3b9ad72a47).

## Where sediment settles

The river network supplies sediment after upstream trapping. Local grade determines how much a reach can retain. Curvature favors the inside of a bend. On straighter stretches, bar position varies along the reach and fades toward both endpoints. A deposit can raise the bed through the waterline in front of the existing rim. Grades range from 6% to 10.5% on fully developed bars. The toe blends into the deeper bed.

The hydraulic footprint, surface elevations and minimum rim stay fixed. Each segment builds its bar before the union chooses the lower bed. Full channel clearance applies throughout the inner half of the local radius, with the original near-bank clearance preserved where there is no bar. Overlaps still enforce each contributing channel's clearance.

Lake beaches follow the terrain contour across overlapping bowls. A shared sediment field controls where the profile builds outward. An independent rock exposure field suppresses the deposit on exposed faces. At selected inlets the sediment load and catchment area set the fan head from 5 m below to 3 m above the lake. The fan widens and descends toward its submerged toe by distance along the inlet. These are geometric approximations of deposition. The planner does not balance sediment volumes.

## Measuring entry

Run the ignored `shore_scan` diagnostic with the same test file in each checkout. From this directory, run `python3 entries.py before.scan after.scan` on the two logs. The original [cliff survey](README.md) matches nearby edges. Here the edge can move, so the comparison matches the same feature and ray IDs, reconstructed survey origins within 1 m, unit directions within 0.01 and reference water levels within 0.1 m.

An entry counts if dry ground rises 0–1 m at 5 m and 0–2 m at 10 m inland, and water is at most 1 m and 2 m deep at those distances offshore. The 20 m column counts samples with water up to 2 m deep at that distance. Missing water and offsets past the survey origin never qualify. Steep banks rise at least 40 m at both 30 m and 100 m inland.

These are discrete regional samples before fine terrain and rendering. They cannot establish continuous walkability, and a ray with multiple crossings may encounter a different island or cove after deposition. Counts describe the survey rays, with four river seeds and two lake seeds. They do not measure shoreline length.

### Results

| [Matched profiles](entries.csv) | Pairs | Gradual before | Gradual after | Steep before | Steep after | Shallow at 20 m before | Shallow at 20 m after |
|---|---:|---:|---:|---:|---:|---:|---:|
| River | 9,265 | 4 | 1,418 | 135 | 126 | 1 | 1,589 |
| Lake | 1,874 | 231 | 370 | 439 | 351 | 165 | 245 |

Of the 88 lake rays that lost the steep classification, 82 still rose at least 40 m within 100 m of the new edge. Removing the 73 lake rays with edge shifts greater than 100 m leaves 1,801 comparisons, with gradual entries increasing from 225 to 339.

The seed 71 river section near (45739, 64134) illustrates the asymmetry. On the deposited bank, depth 10 m from the edge changed from 3.0 m to 0.66 m. The opposite bank stayed at 3.0 m. The seed 71 lake ray near (100108, 85627) moved about 36 m into the water and depth at 10 m fell from 2.88 m to 0.17 m.

### Renderer comparisons

Each pair uses the same camera, terrain grid, cell size, shader time and capture settings. The original #1709 terrain is on the left. The shoreline survey uses resting water. The rendered view adds finer terrain, waves and material shading. The repeated streaks in the water and tiling on some rock faces are present in both versions.

| Site | Seed | Cell size | Camera | Target |
|---|---:|---:|---|---|
| [River bar](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/deposit-bar.jpg) | 71 | 195 | 45600, −276, 63881 | 45721, −374, 64148 |
| [Inlet](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/deposit-cove.jpg) | 1 | 180 | 33923, 295, 4215 | 34154, 194, 4373 |
| [Lake beach](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/deposit-lake.jpg) | 71 | 180 | 100247, −492, 85837 | 100108, −556, 85628 |
| [Cliff](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/deposit-close.jpg) | 71 | 160 | 23955, 121, 139241 | 23915, 24, 139042 |

Use the Durham playground capture command with the values above and `--width 960 --height 540 --res2 5 --radius 3 --time 2 --warmup-seconds 6`.
