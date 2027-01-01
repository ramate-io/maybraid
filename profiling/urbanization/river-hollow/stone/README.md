# River Hollow · A house in one river stone

[Shepherds’ lodges](../lodges/README.md) · [Quay and spring house](../water/README.md) · [Bridge market](../README.md)

[![A timber shopfront and a loft cut into one river boulder](river-stone.webp)](river-stone.webp)

The last shop on this riverbank lane occupies one water-worn boulder about twelve metres across. The shopkeepers hung two lights under the lip and set their screens deep inside the opening. A pale seam in the stone turns into the recess and runs through the rooms.

## Around the stone

| Market junction | Side port |
| --- | --- |
| [![The approach from street level](stone-street.webp)](stone-street.webp) | [![Side opening in the shoulder of the boulder](stone-orbit.webp)](stone-orbit.webp) |

## From the counter to the loft

The cut through the front is wide enough for a pair of counters. Walk between them and turn right to take two flights up to the sleeping loft. The upper opening looks back over the market.

| Under the overhang | Inside the shop |
| --- | --- |
| [![Lanterns and the recessed threshold](stone-sill.webp)](stone-sill.webp) | [![The shop floor and the stair enclosure](stone-shop.webp)](stone-shop.webp) |
| **Sleeping loft** | **Looking back down the lane** |
| [![A bed tucked against the curving inside of the stone](stone-loft.webp)](stone-loft.webp) | [![The upper opening seen from inside](stone-out.webp)](stone-out.webp) |

## Two sites

| Inland, from behind the stone | Riverbank |
| --- | --- |
| [![The unbroken back of the boulder beside the pitched lodges](stone-court.webp)](stone-court.webp) | [![The stone house at the river market](bank.webp)](bank.webp) |

Both sites use seed 73. The planner tries 32 directions from the outer street junctions and adds at most one house. It skips the house if it cannot find dry ground with enough clearance and a manageable climb. Existing shops, crossings and the quay or spring house keep their places. The inland market has 40 households and the riverbank has 31.

## Walk the study

In either walk mode use **P** at the street junction, **U** inside the shop and **I** in the loft.

```sh
cargo run --locked -p maybraid-world-playground --example quarters -- WALK 73 --walk-hollow
cargo run --locked -p maybraid-world-playground --example quarters -- BANK 73 --walk-bank
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 73 hollow stone-street stone-orbit stone-sill stone-shop stone-loft stone-out stone-court
cargo run --locked -p maybraid-world-playground --example quarters -- RIVER 73 hollow-bank river-stone stone-street
```

## Geometry and checks

One continuous surface encloses the chamber, doorway, lookout and round port. The walk survey samples the same shape. The boulder sits partly below grade and leaves terrain intact. The mineral finish samples the stone in three dimensions and adds no parallax march.

The shell uses a shared mesh at each detail level, with 35,336 triangles up close and 16,784 at a distance. The inland scene adds 104 base instances including the steps, joinery and lamps. Furniture uses the existing six-house streaming budget. The geometric walker passed 512 inland and 512 riverbank layouts. Replaying 14 seeds on each of the two sampled terrain grids placed a house in all 28 layouts. Production physics and frame cost remain unmeasured.
