# Island drainage in seed 71

The same eastern island appears at three scales. The headwater pond sits
143 m above the inland sea. Its stream travels about 884 m before reaching
the coast. The water level falls from −486.23 m to −629.43 m in world coordinates.
The [station data](island-streams.csv) covers all six streams in this parent
system, including the two with surveyed headwater ponds.

| 163.84 km region | 12.29 km island group | 1.65 km headwaters |
| --- | --- | --- |
| ![Regional catchment](region.png) | ![Eastern islands](island.png) | ![Headwater pond and stream](headwaters.png) |

These maps use the coarse production terrain, grading and water evaluators.
North on the page is negative Z. Narrow streams disappear below the sample
pitch of the wider views. The game captures below include fine terrain,
pocket water and the rendered water material.

![Island chain in the western part of the sea](archipelago.png)

The archipelago view was taken before the last local pond rim and bank
adjustments. The terrain patch spans 20.48 km with an 80 m sampling pitch.
The pond close-up below uses the final bank profile at a 10 m pitch.

![Island stream from the pond to its mouth](pond.png)

![Valley at the southeastern shore](gorge.png)

The rendered stream has low contrast over pale ground. Some faces in the
gorge still look rectangular at the 50 m capture pitch. The wider maps also
show long straight reaches on the mainland. These are useful limits to
check when reviewing changes to terrain and water.

## How the survey works

The regional plan determines the standing level and grades the lake bed.
A coarse survey identifies connected land surrounded by water. Its second
pass checks the shores again at finer spacing. Dry diagonals connect land
and components touching unresolved terrain are excluded. The default
budget is a 240-cell longest axis, up to 12 candidate islands with 80-cell
local surveys, and up to 16 accepted streams per lake. Lakes spanning less
than 6 km in the survey are skipped.

Each coastal outlet competes for upstream cells. Steep descents to earlier
receivers are preferred, with least-cost cuts through depressions. Runoff
determines which branches become channels. The planner samples the curved
course before solving its levels and rejects a route that misses water or
interferes with a protected channel. Where the source has enough runoff
and a containing rim, a small pond shares a level with the spillway.

The stream owns the water column inside its channel. Its last station shares
the parent's water level. The parent bed and retained relief are resolved
before the local stream bed. The planner currently supports one generation
of island drainage. It does not recursively populate the new ponds.

## Reproduction

Run from the repository root with the same toolchain as Durham. The 3D
commands require a display. These captures used Mesa software Vulkan and
Xvfb with a bounded terrain patch. Wall time includes loading and readback.

```sh
cargo run -p durham-playground -- overview --seed 71 --drainage \
  --center 81920 81920 --extent 163840 --pixels 800 --output captures/region
cargo run -p durham-playground -- overview --seed 71 --drainage \
  --center 105800 84300 --extent 12288 --pixels 530 --output captures/island
cargo run -p durham-playground -- overview --seed 71 --drainage \
  --center 107170 83000 --extent 1650 --pixels 600 --output captures/headwaters
cargo run -p durham-playground -- capture --seed 71 --time 2 \
  --width 960 --height 540 --radius 4 --res2 5 --cell-size 2560 \
  --camera 77500 5150 99700 --target 76100 -550 95400 \
  --warmup-seconds 6 --timeout-seconds 480 --output captures/archipelago
cargo run -p durham-playground -- capture --seed 71 --time 2 \
  --width 960 --height 540 --radius 4 --res2 5 --cell-size 320 \
  --camera 107300 55 83390 --target 107180 -543 82976 \
  --warmup-seconds 6 --timeout-seconds 480 --output captures/pond
cargo run -p durham-playground -- capture --seed 71 --time 2 \
  --width 960 --height 540 --radius 4 --res2 5 --cell-size 1600 \
  --camera 98900 3230 106550 --target 101370 -120 108550 \
  --warmup-seconds 6 --timeout-seconds 480 --output captures/gorge
```
