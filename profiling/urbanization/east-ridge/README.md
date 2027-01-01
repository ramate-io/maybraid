# East Ridge

[See the revised roofs, circular ports and bell tower](roofs/README.md). This page records the first inhabited pass.

[Compare the street](#on-the-same-bend) · [Enter a shop](#from-the-counter-to-the-garden) · [Change the seed](#a-second-layout) · [Read the plans](#three-hillsides) · [Walk the site](#walk-the-site)

Enter from the lower stair, turn at the back of the workshop and climb into the room above. An upstairs door can open onto a planted terrace. Across the lane, two households can share a covered walk over the public stair.

[![East Ridge on the Discovery slope](hillside.webp)](hillside.webp)

## On the same bend

On the Discovery hillside, seed 17 fits **23 shops and 17 upstairs homes**. The public stair climbs 13.61 m between the lowest and highest of 33 junctions. There are 19 gardens, four covered crossings and two back lanes. The earlier study remains available with `legacy-ridge`.

| Earlier East Ridge | Inhabited East Ridge |
|---|---|
| [![Earlier roofline](../final/frames/ridge-hillside.webp)](../final/frames/ridge-hillside.webp) | [![New roofline](hillside.webp)](hillside.webp) |
| [![The old bend](../final/frames/ridge-crook.webp)](../final/frames/ridge-crook.webp) | [![The bend today](crook.webp)](crook.webp) |
| [![The old landing](../final/frames/ridge-incline.webp)](../final/frames/ridge-incline.webp) | [![The new landing](incline.webp)](incline.webp) |

The two wings of the new roof slope toward a low timber beam. Look under the longer leaf for a narrow insert of pale porcelain. It passes diffuse light through the glaze. The original sweeping tile roofs, timber screens, round windows, plants and shop signs remain in the mix. Beneath the plaster, deeper retaining walls use basalt and smaller footings use ashlar.

[![Across the upper roofs](east.webp)](east.webp)

## From the counter to the garden

The stair can run along either wall. It rises 2.82 m in two flights. In a home with a garden, the bed lies against the side wall to leave a clear path through the back door. At an angled exit, the planting boxes and seat stop short to make room for the turn.

| Approach | Destination |
|---|---|
| [![Shop entrance](ridge-door.webp)](ridge-door.webp) | [![A shop counter](hollow-shop.webp)](hollow-shop.webp) |
| [![First flight](hollow-stair.webp)](hollow-stair.webp) | [![Loft](hollow-home.webp)](hollow-home.webp) |
| [![Through the garden door](garden.webp)](garden.webp) | [![Looking back into the house](return.webp)](return.webp) |

The timber shutter beside the garden door is fixed open. Walk out past the planting box and look down. A stair descends to another public landing. Look up and you can see the covered crossing between the two houses opposite.

[![Back to the public stair from the bakery garden](garden-lane.webp)](garden-lane.webp)

The crossing steps to meet the threshold on the far side.

| From the street | On the crossing |
|---|---|
| [![Under the crossing](bridge-lane.webp)](bridge-lane.webp) | [![The house opposite](ridge-span.webp)](ridge-span.webp) |

## A second layout

On the same Discovery slope, seed 102 fits **27 shops and 20 upstairs homes**. Its 22 gardens all end at the terrace. Only two pairs of homes share a covered walk. Seed 17 gives you more ways across the stair and two more routes out the back.

| Seed 17 | Seed 102 |
|---|---|
| [![East Ridge from above](hillside.webp)](hillside.webp) | [![A second layout](hillside-102.webp)](hillside-102.webp) |
| [![Along the hillside](east.webp)](east.webp) | [![The second roofline](east-102.webp)](east-102.webp) |
| [![First garden](garden.webp)](garden.webp) | [![Second garden](garden-102.webp)](garden-102.webp) |
| [![Below a crossing](bridge-lane.webp)](bridge-lane.webp) | [![Second crossing](bridge-lane-102.webp)](bridge-lane-102.webp) |

## Three hillsides

These plans use a fixed grade of `y = 80 − 0.115x + 0.07z`. The Discovery terrain above has different slopes, so even seed 17 fits different buildings. The ring marks the selected house. Gold lines cross the street upstairs. Mint lines leave through a garden. Each room diagram faces the street at the bottom and simplifies the furniture.

| Seed 28 · House 2 | Seed 102 · House 25 | Seed 17 · House 1 |
|---|---|---|
| [![An upper bridge and street return](site-28.svg)](site-28.svg) | [![A shared garden route](site-102.svg)](site-102.svg) | [![Six loops](site-17.svg)](site-17.svg) |
| [![House 2](plan-28.svg)](plan-28.svg) | [![House 25](plan-102.svg)](plan-102.svg) | [![House 1](plan-17.svg)](plan-17.svg) |
| The front bridge leads to house 1. A rear stair returns to a different junction. | The bridge leads to house 24. The back garden connects to house 31. | Five bridges span the street. All 33 gardens end at a low wall. |

Across [512 seeds](Seeds.csv), the furnished geometry survey checked both directions along the street network, through 17,529 shops and up to 12,841 homes. It covered 14,503 gardens, 1,815 bridges and 274 rear lanes. Through routes are rare. Of 11,458 upstairs gardens, 152 had an onward connection, spread over 130 layouts. In 53 homes you can take a front crossing or leave through the back garden. A rear lane can have two garden entrances, so the exit count in the table can exceed the lane count.

The survey includes every furnished interior simultaneously and uses a 68 cm wide walker. It tests modeled geometry on the fixed slope. The preview walker also completed round trips on seeds 17, 28, 102 and 375, including a garden connection and a stair to another street. Terrain collision and movement with the production player controller remain unverified.

## How much stays loaded?

Across all 512 layouts on the fixed slope, every shop kept its original location, elevation, orientation and footprint. The base district grew by **6.8%**. A first visit to the shop camera selected furnishings for an average of 3.1 addresses. The limit is six. That kept **90.4% of furnishing instances** unloaded across the sample.

| Mean generated instances per seed | Earlier | Inhabited |
|---|---:|---:|
| Base district | 12,546 | 13,404 |
| Additional furnishings at the shop camera | 0 | 369 |
| Additional furnishings if every room were active | 0 | 3,847 |

The [seed table](Seeds.csv) records each sample. The shop camera starts with an empty selection. During a walk, an address enters the selection within 9 m and gets another 1.35 m of leeway once active. These are counts before visual culling. GPU time remains unmeasured.

## Walk the site

Use WASD to move and the arrows to look around. R returns to the shop, T faces the stair, F goes upstairs, and L faces the garden when available. Escape exits.

```sh
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 17 --walk-ridge
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 17 ridge
cargo run --locked -p maybraid-world-playground --example quarters -- PRIOR 17 legacy-ridge hillside crook incline
cargo test --locked -p urbanization-developments --lib ridge_
cargo test --locked -p urbanization-developments --lib ridge_corpus -- --ignored --nocapture
cargo test --locked -p maybraid-world-playground --example quarters ridge_walk
```
