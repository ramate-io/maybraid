# East Ridge · Roofs and windows

[The bell tower](#the-bell-tower) · [Street comparisons](#at-the-bend) · [The roof stair](#up-to-the-terrace) · [Floor plan](#a-house-with-three-ways-out) · [Earlier pass](../README.md)

The flat stone parapets and little red wind scoops are back. On the Discovery hillside, seed 17 has **nine flat roofs, eight tiled roofs and six covered terraces**. The 23 shops, 17 upstairs homes, four bridges and two back lanes keep their places.

[![Roofs across the slope](east.webp)](east.webp)

## The bell tower

The stepped granite piers, contrasting arch stones, suspended bell and tilted ring all come from the earlier tower. The eye above the bell is open to the sky. A high central gable and two lower ridges spread the roof out over the edges of the stonework. The outer eaves dip and turn up again beyond their braces.

| Original tower | East Ridge |
|---|---|
| [![First tower](old-bell.webp)](old-bell.webp) | [![East Ridge gables](bell.webp)](bell.webp) |
| [![Three stacked roofs](old-bell-high.webp)](old-bell-high.webp) | [![Three ridges](bell-high.webp)](bell-high.webp) |
| [![Original approach](old-bell-street.webp)](old-bell-street.webp) | [![From the new approach](bell-street.webp)](bell-street.webp) |

The original tower remains on the legacy hillside and in the other districts.

## At the bend

| First inhabited pass | Revised East Ridge |
|---|---|
| [![Earlier hillside](../hillside.webp)](../hillside.webp) | [![Mixed roofs](hillside.webp)](hillside.webp) |
| [![Earlier bend](../crook.webp)](../crook.webp) | [![Under the crossing](crook.webp)](crook.webp) |
| [![Earlier landing](../incline.webp)](../incline.webp) | [![On the stair](incline.webp)](incline.webp) |
| [![Earlier garden](../garden.webp)](../garden.webp) | [![Across the terrace](garden.webp)](garden.webp) |
| [![Earlier back lane](../garden-lane.webp)](../garden-lane.webp) | [![Back lane](garden-lane.webp)](garden-lane.webp) |

Some houses retain the timber screens. Others have circular ports with a pale alloy lip, a fine brass inner edge and a short enamel visor. The smaller panes are glazed. The large upper opening goes through the wall.

| Looking up | Looking out |
|---|---|
| [![From the lane](port.webp)](port.webp) | [![Through the port](port-in.webp)](port-in.webp) |

## Up to the terrace

Every house with raised wings has a second stair. The stair turns back on itself and opens beside a rail, with a bench on the other side of the deck. The flat and tiled roofs cap the rooms below and have no stair.

[![The whole house](roof-line.webp)](roof-line.webp)

| Upstairs landing | Beneath the wings |
|---|---|
| [![At the second stair](roof-stair.webp)](roof-stair.webp) | [![On the roof](roof-seat.webp)](roof-seat.webp) |

## A house with three ways out

On the fixed test slope, seed 28, house 2 has a bridge to house 1, a garden stair to a public junction and a stair up to the roof. The site plan highlights houses with roof stairs. Floor diagrams simplify the furniture. The street is at the bottom.

| Roof stairs on the hillside | House 2 |
|---|---|
| [![House 2 circled](site-28.svg)](site-28.svg) | [![Shop, home and terrace](plan-28.svg)](plan-28.svg) |

Across [512 layouts on the same test slope](Seeds.csv), the survey checked the approach and return through every furnished home, including both flights on each of the 4,358 roof terraces. The preview walker made separate round trips through a garden and to a roof on seeds 17, 28, 102 and 375.

| Roof | Buildings | Share |
|---|---:|---:|
| Flat with wind scoop | 6,551 | 37.4% |
| Swept tile | 6,620 | 37.8% |
| Walkable covered terrace | 4,358 | 24.9% |

The average base district grew from 13,404 to 13,839 instances before culling. The six-address furnishing limit is unchanged. GPU timing and traversal with the production controller remain unverified.

## Walk the site

Use **N** to face the second stair in a house with a terrace. Walk up, turn across the landing and come back up the next flight. **R** returns to the featured shop. **F** goes to its home and **L** to its garden. These can be in a different building from the roof stair.

```sh
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 17 --walk-ridge
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 17 ridge bell bell-high port roof-stair roof-seat hillside
cargo run --locked -p maybraid-world-playground --example quarters -- PRIOR 17 legacy-ridge bell bell-high hillside
cargo test --locked -p urbanization-developments --lib ridge_corpus -- --ignored --nocapture
cargo test --locked -p maybraid-world-playground --example quarters ridge_walk
```
