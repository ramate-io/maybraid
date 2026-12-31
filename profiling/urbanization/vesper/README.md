# Vesper · Hanging galleries

[![The great bell over the orchard](vesper-crown.webp)](vesper-crown.webp)

From the bank, climb onto the ring and take the right-hand bridge. At the next pod, turn towards the great bell. Follow the woven runner to the listening hall, circle the seats and look for the gap in the rail. The first spiral leads to the reading tables. The second takes you below the bridges.

[Same cameras](#same-cameras) · [Walk through Vesper](#walk-through-vesper) · [Compare seeds](#compare-seeds) · [Routes and cost](#routes-and-cost)

## Same cameras

Seed 73, at the same site, camera poses and sky phase as [the earlier build](https://github.com/ramate-io/maybraid/tree/72208288efd36e01417d6a0ed90117d37c1fc4a3). Open any image at its captured size.

| Earlier | Hanging galleries |
| --- | --- |
| [![Bank, earlier](old-silk.webp)](old-silk.webp) | [![Bank, revised](silk.webp)](silk.webp) |
| [![Orchard, earlier](old-vesper.webp)](old-vesper.webp) | [![Orchard, revised](vesper.webp)](vesper.webp) |
| [![Balcony, earlier](old-balcony.webp)](old-balcony.webp) | [![Balcony, revised](balcony.webp)](balcony.webp) |
| [![Listening hall, earlier](old-throat.webp)](old-throat.webp) | [![Listening hall, revised](throat.webp)](throat.webp) |
| [![Skyline, earlier](old-choir.webp)](old-choir.webp) | [![Skyline, revised](choir.webp)](choir.webp) |

The original horn profile still sets the skyline. The colour changes across the flutes come from a painted lining, a fine vein and a cool highlight that follows the viewing angle. The brass ribs turn with the shell. Three stays hold a light inside the mouth. The largest trees stand outside the ring to keep the view from the crossing clear. They obscure more of the bells from the original skyline camera. The new overhead view at the top looks across the canopy.

On the way down, the roof fabric gives way to glazed skirts, tilted bronze uprights and shaded, oval lights. A dipped canopy marks the open side of each floor. The porch fittings vary with the room behind them.

## Walk through Vesper

| Along the route | From the next landing |
| --- | --- |
| [![Bank stair](vesper-landing.webp)](vesper-landing.webp) | [![Crossing](crossing.webp)](crossing.webp) |
| [![Spiral landing](vesper-stair.webp)](vesper-stair.webp) | [![Reading room beneath the hall](vesper-hall.webp)](vesper-hall.webp) |
| [![Scroll table](vesper-loft.webp)](vesper-loft.webp) | [![Orchard porch](vesper-porch.webp)](vesper-porch.webp) |
| [![Sleeping floor](vesper-nest.webp)](vesper-nest.webp) | [![Stacked galleries from outside](vesper-stack.webp)](vesper-stack.webp) |
| [![Piles beneath the walk](vesper-roots.webp)](vesper-roots.webp) | [![Light inside the horn](clapper.webp)](clapper.webp) |

[![The long red crossing to the listening hall](vesper-walk.webp)](vesper-walk.webp)

## Compare seeds

Each plan has a ten-pod ring and a public hall. One pod in each of four pairs gets a direct route to the hall. Pod 9 always provides the short return to the entrance. Heights settle against neighbouring landings to keep grades at or below 22.5%. The hall and at least three outer pods have a second lower floor.

| Seed 73 · 29 levels | Seed 114 · 27 levels |
| --- | --- |
| [![Plan 73](vesper-plan.webp)](vesper-plan.webp) | [![Plan 114](114-vesper-plan.webp)](114-vesper-plan.webp) |
| [![Orchard 73](vesper.webp)](vesper.webp) | [![Orchard 114](114-vesper.webp)](114-vesper.webp) |
| [![Bank 73](silk.webp)](silk.webp) | [![Bank 114](114-silk.webp)](114-silk.webp) |
| [![Bridge 73](vesper-walk.webp)](vesper-walk.webp) | [![Bridge 114](114-vesper-walk.webp)](114-vesper-walk.webp) |
| [![Stack 73](vesper-stack.webp)](vesper-stack.webp) | [![Stack 114](114-vesper-stack.webp)](114-vesper-stack.webp) |

## Routes and cost

The [survey](Survey.csv) covers seeds 0–511. It found 456 combinations of bridge connections and floor counts, 26–30 levels per plan and 13,819 occupied levels in total. The ring and spiral floor plans remain recognizable across seeds. A level here means a furnished deck, workroom or lower living floor. Every pod has at least one room below the deck.

A 0.35 m radius, 1.8 m tall probe samples the annular walks, radial paths, bridge exits and every spiral tread. The test checks support on the swept floors and steps, and clearance against selected wall, rail and furniture shapes. It also checks the height and overlap at both ends of each span, grade, tree positions and separation from other pods. The survey records horizontal distances to the bridge centreline. Tree roots keep at least 6.2 m from pod edges and 7.7 m from bridge centrelines. The test omits foliage, hanging fabric and other small ornaments. Player-controller traversal, especially on turns, joins and the approach from uneven terrain, still needs verification.

### Geometry and detail

* A four-byte seed reconstructs the plan. A two-byte pod and level address reconstructs a furnished floor. The base page includes decks, bridges, stairs, casings and the bells. Each occupied level can add a separate page, with up to six at once. New pages enter within 15 m of the level volume. Existing pages stay eligible through 19 m, subject to the nearest-six limit.
* In the quarters example, GPU selection uses shared bounds and one error value for the shell, lining and rolled lip. The fluted shell uses 108 × 30 intervals near the viewer and 54 × 15 at distance. The gallery skins use 72 or 36 spans. The GPU can cull grouped exterior trim beyond 96 m, hall and circulation furnishings beyond 24 m, workrooms beyond 16 m and small fittings beyond 12 m.
* On seed 73 the previous capture placed 6,674 parts. The new base has 6,835 instances. Furnishing all 29 levels at once would bring it to 8,231. Even with the six largest pages it reaches only 7,253. Across the survey the largest such bound was 7,382 instances. The tests cap logical instance and lamp data at 352 KiB, excluding allocation overhead, templates and GPU buffers.

[GPU readbacks](Buffers.csv) from software Vulkan count submitted district geometry. Upload size depends on the order of the views. Shadow counts include repeated work across cascades. These figures exclude the orchard and terrain. Hardware frame times remain unmeasured.

| Seed 73 | Resident instances | Page bytes | Template bytes | Camera triangles | Shadow triangles |
| --- | ---: | ---: | ---: | ---: | ---: |
| Orchard | 6,835 | 1,275,100 | 2,298,720 | 285,784 | 285,988 |
| Bank | 6,925 | 1,299,972 | 2,298,720 | 494,616 | 535,292 |
| Crossing | 6,835 | 1,275,100 | 2,298,720 | 265,172 | 556,132 |
| Listening hall | 7,042 | 1,325,832 | 2,298,720 | 273,888 | 663,088 |
| Stair | 6,925 | 1,299,972 | 2,298,720 | 118,088 | 512,388 |
| Reading room | 7,176 | 1,365,152 | 2,298,720 | 311,848 | 699,988 |
| Sleeping floor | 7,066 | 1,340,104 | 2,298,720 | 114,084 | 564,852 |

### Reproduce

Run from the repository root. The canopy view starts with a fresh catalog. Seed 114 uses the same settings for the five comparison cameras.

```sh
cargo test --locked -p maybraid-world-playground -p urbanization-developments -p building-shaders --lib --example quarters
cargo test --locked -p urbanization-developments --lib vesper_corpus -- --ignored --nocapture

export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy
export MAYBRAID_SKY_PHASE=0.56 MAYBRAID_QUARTER_AUDIT=1
cargo run --locked -p maybraid-world-playground --example quarters -- out/vesper 73 \
  vesper-hall silk balcony vesper crossing throat clapper vesper-stair vesper-walk \
  vesper-stack vesper-loft vesper-nest vesper-porch vesper-landing \
  vesper-roots vesper-plan choir
cargo run --locked -p maybraid-world-playground --example quarters -- out/vesper-crown 73 vesper-crown silk
cargo run --locked -p maybraid-world-playground --example quarters -- out/vesper-114 114 \
  silk vesper vesper-plan vesper-walk vesper-stack
```
