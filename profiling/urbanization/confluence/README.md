# Confluence

[Updated street finishes and pillar comparison](weathering/README.md) · The frames below show the first occupied version.

[Compare streets](#the-old-mix) · [Step inside](#inside-the-rain-house) · [Check the plans](#the-hillside) · [Walk the market](#walk-the-market)

The apothecary lives in one of the tall mud houses. Cups threaded onto a line carry rain from the parapet to the old jar by the door. Three strokes of paint on the other pier mark high water. Across the way, a much shorter house keeps its low roof and has room for customers to sit.

[![The apothecary beside a lower mud house](rain-house.webp)](rain-house.webp)

## The old mix

The market uses the earlier rules for choosing an earthen rain house, a timber shop, a vaulted workshop or a pale canal house at each address. The timber ends, [strings of lanterns](prior-stairs.webp) and small trade signs are back. The [bridge version of River Hollow](../river-hollow/README.md) remains available separately.

Both columns show seed 73. The camera names follow the rank of each street by slope and shop count, so the vaults and the corner change names. The pairs below follow the actual buildings. The inhabited market keeps the wider stair treads and clears space for rear courts, which changes some planting and street edges.

| Earlier Confluence | Inhabited Confluence |
|---|---|
| [![Bend before](prior-crook.webp)](prior-crook.webp) | [![Bend now](crook.webp)](crook.webp) |
| [![Lanterns before](prior-fork.webp)](prior-fork.webp) | [![Lanterns now](fork.webp)](fork.webp) |
| [![Vaulted shops before](prior-row.webp)](prior-row.webp) | [![Vaulted shops now](stairs.webp)](stairs.webp) |
| [![Incline before](prior-incline.webp)](prior-incline.webp) | [![Incline now](incline.webp)](incline.webp) |
| [![Corner before](prior-bend.webp)](prior-bend.webp) | [![Corner now](row.webp)](row.webp) |
| [![Roofline before](prior-hillside.webp)](prior-hillside.webp) | [![Roofline now](hillside.webp)](hillside.webp) |

## Inside the rain house

At the hanging mortar sign, look through the shop to the yard. The apothecary hangs herbs above the [drawers](drawers.webp) and works at a side counter so the aisle stays open. The stair folds back under the same parapet. A rolled shade, a lamp and a shelf of water vessels sit beside the bed.

| From the street | From the room |
|---|---|
| [![Cups and rain jar](rain-chain.webp)](rain-chain.webp) | [![Through the door](clay-door.webp)](clay-door.webp) |
| [![Herbs, mortar and drawers](hollow-shop.webp)](hollow-shop.webp) | [![Work aisle towards the street](work-aisle.webp)](work-aisle.webp) |
| [![First flight](hollow-stair.webp)](hollow-stair.webp) | [![Sleeping loft](hollow-home.webp)](hollow-home.webp) |

Back on [the street](bend.webp), the other households keep their own equipment. The tallest shops have a middle floor for packing stock. Where the slope allows, a rear door gives the workshop another place to work outside.

| Coffee and bread | Pots and parcels |
|---|---|
| [![Coffee](brew.webp)](brew.webp) | [![Pottery](wheel.webp)](wheel.webp) |
| [![Oven](oven.webp)](oven.webp) | [![Packing room](packing.webp)](packing.webp) |
| [![Work court](back-step.webp)](back-step.webp) | [![Potter’s shop](potter.webp)](potter.webp) |

## The hillside

[![The settlement on sampled terrain](souk.webp)](souk.webp)

The rendered hill rises 8.2 m. Its 37 shops include nine on a single level, twenty with one loft and eight with two lofts. That makes **73 occupied levels**, 28 rear courts and one through lane. No bridge crosses the lantern street.

The [512 test sites](Sites.csv) use a fixed slope to isolate seed variation. Even seed 73 fits a different set of lots there. On that slope every seed includes all four building types. Each layout has five to seven independent street loops. A through lane fits on 303 hillsides.

| Earthen | Timber | Vaulted | Canal | Lofts | Courts | Through lanes |
|---:|---:|---:|---:|---:|---:|---:|
| 4,810 | 3,017 | 4,638 | 5,064 | 18,115 | 11,603 | 465 |

The route survey furnishes every shop and probes the streets, doors, stairs, lofts, courts and exits. The preview walker also checks the climb and return. These checks leave production player movement unverified.

The shell includes stairs, openings and landings. The renderer selects fittings for up to six nearby addresses, including their upper levels. The [capture counters](Buffers.csv) include the shell page and nearby detail pages. They measure geometry and residency. GPU frame time remains unmeasured.

## Walk the market

Use WASD and the arrow keys. R returns to the shop, T faces the stairs, F visits the highest loft and L looks back down the work aisle.

```sh
cargo run -p maybraid-world-playground --example quarters -- OUT 73 --walk-confluence
cargo run -p maybraid-world-playground --example quarters -- OUT 73 confluence
cargo run -p maybraid-world-playground --example quarters -- PRIOR 73 legacy crook fork stairs row incline bend hillside
cargo test --locked -p urbanization-developments --lib confluence_corpus -- --ignored --nocapture
cargo test --locked -p maybraid-world-playground --example quarters confluence_walk
```

The default hillside and `souk` select inhabited Confluence. Use `legacy` for the original street study, `hollow` for the bridge study and `--walk-hollow` for its walkthrough.
