# The Dye Mill

The wheel anchors the workshop to the river. Look along the roofline for the wind tower, then follow the pier to the second arch. The tower moves with the gallery bay that supports it. A shorter landing stops one piling earlier, leaving the approach to the arch open.

| Seed 73 · Original | Seed 5 · Central tower | Seed 4 · Wheel end |
|---|---|---|
| [![Left tower and full pier](mill-73.webp)](mill-73.webp) | [![Central tower and short pier](mill-5.webp)](mill-5.webp) | [![Right tower and full pier](mill-4.webp)](mill-4.webp) |
| [![Two vats share the left bay](floor-73.svg)](floor-73.svg) | [![Two vats line the rear wall on the right](floor-5.svg)](floor-5.svg) | [![Two vats flank the entrance](floor-4.svg)](floor-4.svg) |

The river is at the bottom of each plan. The gold bar marks the tower overhead. The dashed lines trace the landing approach and the two-metre cross aisle. The three colored vats occupy three of five stations, leaving the entry and wheel shaft clear.

## What varies

Across [512 measured seeds](Seeds.csv), all **60 layouts** appeared. This counts three tower positions, two pier lengths and ten sets of vat locations. Changing roof tiles, hanging cloth or which dye goes into each vat adds visual variety without affecting this count.

| Washing pier | Left tower | Central tower | Right tower | Structural panels | Joinery pieces |
|---|---:|---:|---:|---:|---:|
| Full · 9.75 m | 156 | 87 | 89 | 688 | 199 |
| Short · 6.83 m | 92 | 50 | 38 | 687 | 189 |

Seed 73 matched the [previous generator](https://github.com/ramate-io/maybraid/commit/e158febb129cb3fe7f5229c762a39ea028867630) panel for panel, including placement and materials. Across seeds 0–511, repeated builds agreed, medium and high detail shared the same structure, and each dry pad matched its earlier footprint. The full pier keeps the original piece count. The short one saves nine planks, a piling and its cap.

## Verification

The [workshop tests](../../../maybraid/world/layers/urbanization/developments/src/development/dye_house/mill.rs) check clearance around the vats. The [bank tests](../../../maybraid/world/layers/urbanization/developments/src/development/dye_house.rs) check the tower support, landing and wheel position. Player movement through the workshop and the fit of the rear floor against the bank still need a separate check.

```sh
cargo test --locked -p urbanization-developments --lib dye_house
```

All three images use the first capture (`*.warmup.png`) from the same camera on the Discovery river bend. Once the bank and wheel site are ready, the preview waits until frame 126 at most for distant terrain. The previous 300-frame wait triggered a particle buffer error here. The example now waits for the final screenshot to return before exiting.

```sh
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy
for seed in 73 5 4
do
  cargo run --locked -p maybraid-world-playground --example riverbank -- \
    "/tmp/mill-$seed.png" 21786 20726 2.7488935 10 8 26 0 6.35 1.8 0.87 0.56 "$seed"
done
```
