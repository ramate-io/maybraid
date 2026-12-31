# Saffron Exchange

[Open design and playtest checklist](Streets.md#follow-up-checklist)

**[Cross streets, courtyards and access maps](Streets.md)**

**[Three watch roofs and the street survey](Roofs.md)** · [Restored paving and wall walk](Gate.md)

The views and measurements below document the first merchant-house pass.

Follow the brass lines under six vaulted bays to the fountain. A row of suspended weights marks the market gate. Look for the same traders’ seal in miniature above the water.

## Four matched views

Seed 73, the same cameras and afternoon light on both passes. Open a frame for the full image.

<!-- comparisons -->
| Before | After |
| --- | --- |
| [![Street before](views/lane-before.webp)](views/lane-before.webp) | [![Street after](views/lane.webp)](views/lane.webp) |
| [![Vault before](views/bazaar-before.webp)](views/bazaar-before.webp) | [![Vault after](views/bazaar.webp)](views/bazaar.webp) |
| [![Skyline before](views/town-before.webp)](views/town-before.webp) | [![Skyline after](views/town.webp)](views/town.webp) |
| [![Rampart before](views/rampart-before.webp)](views/rampart-before.webp) | [![Rampart after](views/rampart.webp)](views/rampart.webp) |
<!-- end comparisons -->

## The market

![The weigh house seen from the street](views/saffron-gate.webp)

Broad washes of plaster carry most of the color. The small highlights belong to the weight tips, lamp frames and glaze. On the ground, 1.58 m flags give way to a border of 19 cm tiles and smaller paving beside the stalls. Two polished tracks run the length of the aisle.

![A closer look at the stall and the woven hem](views/saffron-wares.webp)

On the [stall awnings](../../../maybraid/world/layers/urbanization/developments/src/quarters/bazaar/trade.rs), five scallops pull the embroidery down with the cloth. Look for the unglazed feet on the pots, a combed line at the shoulder and scoops left in the spice bowls. Indigo and madder repeat from the canopy down to the counter.

## Merchant houses

Every merchant house has a shop and a side aisle. The taller houses have stairs through the floor slabs. Four houses lead to roof crossings. The four landmark towers and the wall drums remain exterior scenery. The shops share a floor plan, with different stock and furnishings for each trade.

<!-- directory -->

| Seed | Houses | Furnished floors | Garden plots | Southern crossing |
| ---: | ---: | ---: | ---: | ---: |
| 73 | 37 | 87 | 2 | 22.5 m |
| 17 | 38 | 82 | 1 | 31.5 m |
| 114 | 39 | 90 | 0 | 22.5 m |
| 0 | 38 | 89 | 1 | 22.5 m |

The market axis stays fixed. Each seed varies the bends in the side streets, frontage widths, heights, goods and room uses. The southern crossing can move one bay and rear plots can become gardens. Crossing positions are measured from the center of the market.

## Upstairs

Start in house 04 on the west side of the vault. On seed 73 the ceramics merchant sleeps above the shop. The stair runs up the left wall and returns along the open side of the well. Next door in house 05 the same landing opens into a tea room.

![The ceramics counter in house 04](views/saffron-shop.webp)

| Stair from the shop | Sleeping room above |
| --- | --- |
| [![Stair and handrail](views/saffron-stair.webp)](views/saffron-stair.webp) | [![Sleeping room](views/saffron-home.webp)](views/saffron-home.webp) |

![Tea room in house 05](views/saffron-tea.webp)

## Returning to the street

| Grower’s court | Fountain and smaller seal |
| --- | --- |
| [![Rear garden](views/saffron-garden.webp)](views/saffron-garden.webp) | [![Fountain](views/saffron-court.webp)](views/saffron-court.webp) |

| Roof crossing on seed 73 | One bay farther out on seed 17 |
| --- | --- |
| [![Near crossing](views/saffron-roof.webp)](views/saffron-roof.webp) | [![Far crossing](views/seed17-roof.webp)](views/seed17-roof.webp) |

## Cost

The original seed 73 exterior placed 9,268 instances. The new exterior uses 4,428. Rails, pier details, dome ribs and window surrounds each share mesh templates. Expanding all rooms at once would bring the total to 9,191.

The [merchant register](../../../maybraid/world/layers/urbanization/developments/src/quarters/bazaar/houses.rs) takes 960 bytes including reserved capacity on this build. A floor address takes two bytes. The CPU admits at most eight nearby floors within 18 m and can retain them to 22 m. The shell plus the eight largest floor payloads and lights totals at most **242,496 bytes** on seed 73. This counts logical instances and lamps only. The renderer also needs GPU buffers and templates.

The [GPU catalog](../../../maybraid/world/playground/examples/quarters/lod/catalog.rs) selects visible detail on resident pages. Hall goods and stairs enter at 24 m, room finishes at 16 m and fittings at 12 m. Once visible, each layer can remain visible for another 25% of its range. A stair inside a house also needs its floor page to be resident. Each dome and its slender supporting columns share a visibility box so that the skyline holds together at range.

### Renderer measurements

The skyline starts cold. Later views reuse templates. Page and template sizes are GPU buffer contents. The camera column counts triangles selected for the main view. Shadow submissions count indirect calls across cascades, including empty draws.

| View | Floor pages | Resident instances | District entities | Page bytes | Template bytes | Camera triangles | Shadow submissions |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Skyline | 0 | 4,428 | 121 | 918,672 | 1,340,704 | 360,948 | 785 |
| Crossing | 8 | 4,863 | 152 | 1,021,196 | 1,373,696 | 356,440 | 2,182 |
| Street | 8 | 4,899 | 152 | 1,028,732 | 1,373,696 | 417,958 | 2,171 |
| Vault | 8 | 4,882 | 156 | 1,030,344 | 1,380,416 | 327,540 | 2,248 |
| Ceramics | 8 | 4,889 | 156 | 1,027,060 | 1,380,416 | 125,644 | 2,504 |
| Bedroom | 8 | 4,865 | 156 | 1,020,276 | 1,380,416 | 125,848 | 2,440 |
| Tea room | 8 | 4,876 | 156 | 1,020,016 | 1,380,416 | 168,204 | 2,388 |
| Wall walk | 8 | 4,885 | 156 | 1,023,428 | 1,380,416 | 82,284 | 2,005 |

Shadows still cover off-camera casters. A close room can submit more shadow draws than the entire skyline, even when the room draws fewer camera triangles. This pass keeps the existing shadow system.

The [route checks](../../../maybraid/world/layers/urbanization/developments/src/quarters/bazaar/checks.rs) probe the main aisle, each entrance, counter approach, flight, landing and both crossings. Across seeds 0–511 the checks covered **70–99 furnished floors** per market. The largest shell plus eight-floor bound was 5,218 instances. Every case passed the 256 KiB logical budget including lamps. They sample geometry and floor selection. Full controller traversal, complete outdoor connectivity, production HCSG integration and hardware timing remain unverified.

## Reproduce the views

Captured with the quarters example at 1280 × 800 using software Vulkan. The earlier views use [the previous build](https://github.com/ramate-io/maybraid/commit/1d7089af46a237a2808e6026e7f8af69f6a54676). For the second crossing use seed 17 and the saffron-roof camera. Garden and tea room cameras depend on the generated plots.

```sh
MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56 \
MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_QUARTER_AUDIT=1 \
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/saffron 73 town saffron-roof lane bazaar saffron-gate saffron-wares saffron-shop \
  saffron-home saffron-stair saffron-tea saffron-garden \
  saffron-court rampart

cargo test --locked -p urbanization-developments -p building-shaders --lib
cargo test --locked -p maybraid-world-playground --example quarters
cargo test --locked -p urbanization-developments --lib exchange_corpus -- --ignored --nocapture
```
