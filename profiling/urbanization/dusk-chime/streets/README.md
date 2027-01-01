# Dusk Chime · Where the street divides

[Four markets](#four-markets) · [Street forks](#the-shop-in-the-road) · [Two-storey compounds](#one-household-two-streets) · [Plans](#read-the-plans) · [Walk controls](#walk-the-markets) · [Earlier pass](../README.md)

In seed 0 you walk under the bell with three landings still to climb. In seed 2 you can pass the entire court without leaving the main street. The steps, lanterns, timber screens and glazed counter inlays belong to the same hillside culture.

[![The bell in the middle of the market, seed 0](0-eaves.webp)](0-eaves.webp)

## Four markets

The same camera looks up the same hillside. The bell court occupies 16 metres of street. Its position determines how many landings sit above the arch. Open any frame for the full view.

| 73 · Original inhabited market | 0 · Midway |
|---|---|
| [![Three uninterrupted climbs](73-eaves.webp)](73-eaves.webp) | [![Streets above the bell](0-eaves.webp)](0-eaves.webp) |
| 42 addresses. Three lantern streets end at the bell. | 35 addresses. A fork on landing 3 leads to the bell after landing 4. |

| 2 · Side court | 1 · Summit with a fork |
|---|---|
| [![Bell beside the main street](2-eaves.webp)](2-eaves.webp) | [![Summit above the late fork](1-eaves.webp)](1-eaves.webp) |
| 39 addresses. The tower stands on an outer lane after landing 3. | 35 addresses. The road divides on landing 5. Three gardens break up the rows. |

| Through the middle · 0 | On the side · 2 |
|---|---|
| [![Midway plaza](0-court.webp)](0-court.webp) | [![Side plaza](2-court.webp)](2-court.webp) |
| [![The stair with more homes uphill](0-bell-side.webp)](0-bell-side.webp) | [![Stair beside the outer climb](2-bell-side.webp)](2-bell-side.webp) |
| [![Looking over the lower half of the hill](0-bell-market.webp)](0-bell-market.webp) | [![Looking along the outer climb](2-bell-market.webp)](2-bell-market.webp) |

## The shop in the road

The central flight widens. Two walking routes split around a deeper shop and meet again on the opposite landing. From the first branch, enter the bakery at number 15 in seed 0. The door beyond the counter leads to the second branch.

| Approach · 0 | Through the bakery · 0 |
|---|---|
| [![A house in the middle of the steps](0-fork.webp)](0-fork.webp) | [![Two open doors on opposite streets](0-island.webp)](0-island.webp) |

| Early fork · Seed 2, landing 2 | Late fork · Seed 1, landing 5 |
|---|---|
| [![Second landing with a round window](2-fork.webp)](2-fork.webp) | [![Fifth landing with timber screens](1-fork.webp)](1-fork.webp) |

A garden replaces a pair of shop plots. The lane between the seats and trees gives pedestrians a public way across the slope, even if they never enter a shop.

| First landing · 0 | Sixth landing · 2 |
|---|---|
| [![Seats opposite the trees](0-orchard.webp)](0-orchard.webp) | [![Crossing beside the retaining wall](2-orchard.webp)](2-orchard.webp) |

[![A public bench and a shortcut between streets in seed 1](1-orchard.webp)](1-orchard.webp)

## One household, two streets

On the first landing of seed 0, numbers 4 and 5 belong to one apothecary. The shop and delivery entrance open onto different streets. Both lead to the same covered workbench. Go up either stair to cross again between a shared kitchen and a screened sleeping chamber. At number 6 the upper room belongs to a cloth cutter.

| No. 5 · Delivery entrance | Nos. 5–4 · Workbench |
|---|---|
| [![Shelves for stock and packed crates](0-stores.webp)](0-stores.webp) | [![The ground floor connection](0-merchant.webp)](0-merchant.webp) |

| No. 4 · Kitchen | No. 5 · Sleeping chamber |
|---|---|
| [![Hearth and preparation table](0-kitchen.webp)](0-kitchen.webp) | [![Bed behind timber screens](0-chamber.webp)](0-chamber.webp) |

[![No. 6, the cutting room with hanging lengths of fabric](0-studio.webp)](0-studio.webp)

## Read the plans

Gold lines connect upper floors. Green lines mark ground passages. A gold line inside a green one crosses on both floors. Terracotta marks two-storey buildings, blue marks single-storey buildings and dotted edges mark stalls. Numbers stay with the original lots. A missing number means a garden or a larger neighboring building has taken its place. The tower and planting are schematic.

| 73 · Original | 0 · Midway | 2 · Side | 1 · Summit |
|---|---|---|---|
| [![Plan 73](plan-73.svg)](plan-73.svg) | [![Plan 0](plan-0.svg)](plan-0.svg) | [![Plan 2](plan-2.svg)](plan-2.svg) | [![Plan 1](plan-1.svg)](plan-1.svg) |

### How much changes?

Across [512 seeds](seeds.csv), 67 kept the earlier layout. The other 445 each had one to three public gardens and one to three merchant compounds. The seven landing heights and the footprint still come from the compact Old City plan. The market can have one fork. The short return stair remains common to all the upstairs rooms.

| Feature | Survey result |
|---|---:|
| Bell at summit / midway / on side | 217 / 161 / 134 |
| Markets with a fork | 363 |
| Occupied addresses per market | 35–42 |
| Upper rooms per market | 16–32 |
| Public gardens | 911 |
| Two-storey merchant compounds | 906 |
| Upstairs cutting rooms | 1,947 |

The plan keeps the original lot numbers and a bit mask for occupied addresses. Gardens and merged lots never select a furnishing page. In seed 0 the first gallery shop selects 628 of 3,858 furnishing parts across five addresses. Seed 73 selects 785 of 4,847 across six. The six-address limit is unchanged. These figures count geometry before rendering.

## Walk the markets

From the repository root, choose a seed and start in the shop below the first gallery.

```sh
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 0 --walk-chime
```

Use WASD and the arrows. R returns to the first shop, T visits the stair, F the loft, L the gallery and N the bell stair. The following shortcuts work where the destination exists.

| B | G | K | M |
|---|---|---|---|
| Fork | Public garden | Kitchen | Merchant passage |

To reproduce the matched captures, use the still-camera series. The example skips cameras unavailable on a given seed. Use seed 73 for the earlier inhabited version or `--legacy-chime` for the original static market.

```sh
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_SKY_PHASE=0.56
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 73 --chime-seeds=0,2,1,73 eaves roofs court fork orchard merchant kitchen stores chamber studio island bell-side bell-market
cargo test --locked -p urbanization-developments --lib chime_corpus -- --ignored --nocapture
cargo test --locked -p maybraid-world-playground --example quarters chime_walk
```

The furnished geometry survey checks both directions of the routes across all 512 seeds, including 19,319 address approaches, 12,091 upper rooms and both floors of the 906 compounds. The playground walker separately tests the gallery and bell stair on four seeds and the merchant crossing and new shortcuts on three. Production player traversal and GPU timings remain unverified.
