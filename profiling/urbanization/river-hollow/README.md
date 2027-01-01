# River Hollow

[Step inside a single river boulder](stone/README.md)

[Compare the shepherds’ lodges and river-rock walls](lodges/README.md)

[See the new river quay and inland spring house](water/README.md)

[Confluence](../confluence/README.md) is the default hillside. This study covers the bridge variant.

[Compare the bend](#at-the-bend) · [Walk through a house](#through-the-shop) · [Compare plans](#where-the-back-door-leads) · [Run the study](#run-the-study)

The quickest way across the stair street is through a neighbour’s living room. At this pair of shops the upstairs doors face each other across a timber bridge. Two lengths of cloth shade the crossing and leave a sliver of sky down the middle.

[![Under the two shades, looking into the house opposite](hollow-crossing.webp)](hollow-crossing.webp)

## At the bend

The earlier Confluence study keeps its lanterns, clock faces and mixed shopfronts. River Hollow uses the same terrain planner. The cloth over a display counter picks up the colors of the family's weaving upstairs. Above it, glazed half-vaults and wind scoops break up the ridge. The shade pulls back at steep turns so its pendant clears the next flight.

| Earlier · Confluence | River Hollow |
|---|---|
| [![Earlier bend](../final/frames/crook.webp)](../final/frames/crook.webp) | [![Bend under a bridge](crook.webp)](crook.webp) |
| [![Earlier shopfronts](../final/frames/row.webp)](../final/frames/row.webp) | [![New shopfronts](row.webp)](row.webp) |
| [![Earlier hillside](../final/frames/hillside.webp)](../final/frames/hillside.webp) | [![Vaults and scoops](hillside.webp)](hillside.webp) |

On the rendered hillside, seed 73 fits **37 shops with 37 homes above**, 28 rear courts, five upper crossings and one back lane. The public streets rise 8.2 m between the highest and lowest of 32 junctions.

[![View from above the vaults](hollow-weave.webp)](hollow-weave.webp)

## Through the shop

At the threshold, take the stair on the right. Turn on the back landing and the second flight brings you up beside the front window. Cross to the opposite house or take the same stair back down. The work aisle goes straight through to the rear lane.

| At the door | Beside the bench |
|---|---|
| [![Entrance](hollow-door.webp)](hollow-door.webp) | [![Inside the shop](hollow-shop.webp)](hollow-shop.webp) |
| **First flight** | **The room above** |
| [![Stair at the wall](hollow-stair.webp)](hollow-stair.webp) | [![Sleeping bay and tea shelf](hollow-home.webp)](hollow-home.webp) |
| **Over the landing** | **At midspan** |
| [![Bridge](hollow-crossing.webp)](hollow-crossing.webp) | [![Opposite door](hollow-span.webp)](hollow-span.webp) |
| **Through the back door** | **Looking back to the counter** |
| [![Lane to another junction](hollow-court.webp)](hollow-court.webp) | [![Inside from the deck](hollow-rear.webp)](hollow-rear.webp) |

A different shop on this slope has a potter’s counter. The back deck ends in a planter.

[![Pottery and a sheltered deck](potter.webp)](potter.webp)

## Where the back door leads

These plans hold the ground constant at `y = 80 − 0.115x + 0.07z`. The photos above use sampled terrain. Changing the slope changes which lots fit, even with the same seed.

Blue-grey streets run between the clay-colored houses. Cream marks the entrances, gold marks elevated crossings and green marks the rear courts. A bright green line joins two courts or returns to a street. Select a plan to enlarge it.

| 51 · Joined rear courts | 73 · Nine bridges | 424 · Four back lanes |
|---|---|---|
| [![51](Plan-51.svg)](Plan-51.svg) | [![73](Plan-73.svg)](Plan-73.svg) | [![424](Plan-424.svg)](Plan-424.svg) |

The street is at the bottom of each floor plan. Gold treads show the flight that starts on each floor. The small green strip at the back of the shop opens onto a court. A gold threshold upstairs opens onto a bridge.

| 51 · House 7 | 73 · House 4 |
|---|---|
| [![Right stair and two exits](House-51.svg)](House-51.svg) | [![Left stair with a closed rear wall](House-73.svg)](House-73.svg) |
| Upstairs to house 8, through the rear court to house 18 | Upstairs to house 5, no back door |

Across [512 fixed-slope plans](Sites.csv), the planner fitted 25–45 houses and 5–7 independent street loops per site. The upper network added 1–12 crossings. Only 303 sites had space for at least one back lane. A bench can spill out into a long covered court, while a tight uphill lot ends at the back wall. All homes still share a two-flight stair and a single main upstairs room. The hand of the stair, trade, furnishing placement, roof, views and route options vary.

## Rendering and traversal

The quarter preview retains a seed and one placement and connection record per house. A one-byte address rebuilds both floors of furnishings. The CPU selects up to six nearby houses within 9 m of the building envelope, allowing an extra 1.35 m for already loaded rooms. On supported devices the district renderer selects visual detail on the GPU. The base page includes the shell, stairs, bridges and decks. [Renderer samples](Buffers.csv) count that page too. These are camera and shadow counts from the preview. Hardware timing remains unmeasured.

The geometric survey checks street centrelines, thresholds, both stair flights, work aisles, rear exits and crossings at intervals of at most 5.5 cm, with furnishings present. Across the fixed slope it covered 17,529 homes, 11,603 courts, 3,431 bridges and 465 back lanes. The separate preview walk checks a shop-to-bridge round trip on seeds 0, 51, 73 and 389. Production physics, terrain collision and final player traversal remain unverified.

## Run the study

Use WASD to move and the arrow keys to look. R returns to the entrance, T faces the stair, F visits the upper room, L faces the crossing and Escape exits.

```sh
cargo run -p maybraid-world-playground --example quarters -- OUT 73 --walk-hollow
cargo run -p maybraid-world-playground --example quarters -- OUT 73 hollow-bridges
cargo run -p maybraid-world-playground --example quarters -- PRIOR 73 legacy crook row hillside
cargo test --locked -p urbanization-developments --lib hollow_corpus -- --ignored --nocapture
cargo test --locked -p maybraid-world-playground --example quarters hollow_walk
```

[District overview](souk.webp) · [Earlier study](../final/README.md#river-hollow)
