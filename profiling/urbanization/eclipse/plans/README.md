# Eclipse · Five ways through the sphere

A common shell now holds five floor plans. In the garden you can cross the water at two different heights. In the Assembly the floor drops away and you come out behind the audience. In the Reliquary the entrance hides almost everything.

[![Seed 114 · The hanging garden](114-garden-hall.webp)](114-garden-hall.webp)

[Five halls](#five-halls) · [From the cistern to the spire](#from-the-cistern-to-the-spire) · [Walk it](#walk-it) · [Generation and cost](#generation-and-cost) · [Earlier study](../README.md)

## Five halls

The entrance and overhead cameras match across the five sites. The bridge is at the bottom of each diagram. Turquoise marks suggested paths and gold marks stairs and raised walks. The plans simplify furnishings and railings. Select any image to enlarge it.

### 1 · Sanctum

The original open nave survives. The basin sits at street level, with room to pass on either side. Follow the outer flights for the full view of the crescent.

| Sanctum · seed 73 | View from above |
|---|---|
| [![Sanctum · seed 73](73-floor.svg)](73-floor.svg) | [![View from above](73-eclipse-balcony.webp)](73-eclipse-balcony.webp) |

| At the entrance | On foot |
|---|---|
| [![At the entrance](73-sanctum.webp)](73-sanctum.webp) | [![On foot](73-sanctum-basin.webp)](73-sanctum-basin.webp) |

### 2 · Repository

Walk straight between the stairs to the lower shelves. Each flight of 24 steps reaches the reading bridge at 4.32 m. The desks face one another across the upper stacks.

| Repository · seed 0 | View from above |
|---|---|
| [![Repository · seed 0](0-floor.svg)](0-floor.svg) | [![View from above](0-eclipse-balcony.webp)](0-eclipse-balcony.webp) |

| At the entrance | On foot |
|---|---|
| [![At the entrance](0-repository.webp)](0-repository.webp) | [![On foot](0-repository-stacks.webp)](0-repository-stacks.webp) |

### 3 · Hanging garden

Take 12 steps to the first crossing and turn in front of the spillway. A second flight reaches the upper terrace. You can change sides at either height.

| Garden · seed 114 | View from above |
|---|---|
| [![Garden · seed 114](114-floor.svg)](114-floor.svg) | [![View from above](114-eclipse-balcony.webp)](114-eclipse-balcony.webp) |

| At the entrance | On foot |
|---|---|
| [![At the entrance](114-garden-hall.webp)](114-garden-hall.webp) | [![On foot](114-garden-bridge.webp)](114-garden-bridge.webp) |

[Look down from the upper garden terrace](114-eclipse-garden-high.webp)

### 4 · Assembly

Walk down the central aisle to a stage 2.16 m below street level. Two return stairs lead out at the sides. Follow the outer aisles to the elevated viewing boxes.

| Assembly · seed 4 | View from above |
|---|---|
| [![Assembly · seed 4](4-floor.svg)](4-floor.svg) | [![View from above](4-eclipse-balcony.webp)](4-eclipse-balcony.webp) |

| At the entrance | On foot |
|---|---|
| [![At the entrance](4-assembly.webp)](4-assembly.webp) | [![On foot](4-assembly-floor.webp)](4-assembly-floor.webp) |

| From a private box | The lower reading room |
|---|---|
| [![From a private box](4-eclipse-box.webp)](4-eclipse-box.webp) | [![The lower reading room](0-eclipse-reading.webp)](0-eclipse-reading.webp) |

### 5 · Reliquary

The central path turns three times. The doors alternate sides and move by seed. The cross street offers an exit between the second and third screens. The basin comes into view through the last opening.

| Reliquary · seed 6 | View from above |
|---|---|
| [![Reliquary · seed 6](6-floor.svg)](6-floor.svg) | [![View from above](6-eclipse-balcony.webp)](6-eclipse-balcony.webp) |

| At the entrance | On foot |
|---|---|
| [![At the entrance](6-reliquary.webp)](6-reliquary.webp) | [![On foot](6-reliquary-doors.webp)](6-reliquary-doors.webp) |

## From the cistern to the spire

The same loop works in all five halls. Start at the wide landing before the bridge. Descend either side stair to the lower walk. Turn at the cistern, pass the stores and climb to the street between the halls. Follow the outside of the drum to a rear spire. Climb its two flights, visit the writing room and cross into the gallery. Either curved stair returns to the entrance.

| Below the approach | The cistern |
|---|---|
| [![Below the approach](73-eclipse-low.webp)](73-eclipse-low.webp) | [![The cistern](73-eclipse-water.webp)](73-eclipse-water.webp) |

| Store bays | First flight inside the spire |
|---|---|
| [![Store bays](73-eclipse-store.webp)](73-eclipse-store.webp) | [![First flight inside the spire](73-eclipse-turn.webp)](73-eclipse-turn.webp) |

| Writing room | From the spire into the sphere |
|---|---|
| [![Writing room](73-eclipse-study.webp)](73-eclipse-study.webp) | [![From the spire into the sphere](73-eclipse-crossing.webp)](73-eclipse-crossing.webp) |

| Street · both gardens | Gallery · both crossings |
|---|---|
| [![Street · both gardens](73-street.svg)](73-street.svg) | [![Gallery · both crossings](73-gallery.svg)](73-gallery.svg) |

| Lower level · bridge at bottom | Seed 73 · straight bridge |
|---|---|
| [![Lower level · bridge at bottom](73-cistern.svg)](73-cistern.svg) | [![Seed 73 · straight bridge](73-eclipse.webp)](73-eclipse.webp) |

| Seed 6 · split approach | Seed 114 · two kilns |
|---|---|
| [![Seed 6 · split approach](6-eclipse.webp)](6-eclipse.webp) | [![Seed 114 · two kilns](114-eclipse.webp)](114-eclipse.webp) |

| Seed 0 · Repository | Seed 4 · Assembly |
|---|---|
| [![Repository](0-eclipse.webp)](0-eclipse.webp) | [![Assembly](4-eclipse.webp)](4-eclipse.webp) |

## Walk it

Run from the workspace root with a display available. The first command opens the garden. The second keeps its exterior and substitutes the Assembly.

```sh
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 114 --walk-eclipse
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 114 --walk-eclipse --eclipse-hall=assembly
```

Move with **WASD**, look with the **arrow keys** and exit with **Escape**. **R** resets to the bridge, **L** starts below it, **N** visits the nave, **T** starts inside the east spire and **F** takes you to the gallery. All stops are connected on foot. The optional hall choices are `sanctum`, `repository`, `garden`, `assembly` and `reliquary`.

To capture the five entrances and overhead views in one run, use

```sh
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56
export MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_QUARTER_AUDIT=1
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 73 --eclipse-seeds=73,0,114,4,6 sanctum repository garden-hall assembly reliquary eclipse-balcony
```

## Generation and cost

[512 generated sites](Sites.csv) · [Renderer readbacks](Buffers.csv)

| Hall | Sites | Interior route |
|---|---:|---|
| Sanctum | 95 | Level circuit around the basin |
| Repository | 108 | Two flights and an upper reading bridge |
| Hanging garden | 106 | Two connected terraces |
| Assembly | 111 | Stage below grade and two viewing boxes |
| Reliquary | 92 | Three staggered gates |

All 20 combinations of hall, exterior palette and bridge type appeared. The garden wings keep their variable placement, room assignments and kiln or pool choice. The two spire crossings and the lower court stay fixed. These are five authored room arrangements within a common circulation system. The generator does not invent arbitrary floor plans.

The seed and hall choice fit in **eight bytes**. The shell keeps the load-bearing geometry, stairs and major features resident. Nine furnishing recipes cover the four side halls, two writing rooms, two stores and central hall. Each address takes one byte. Up to four detail pages load at once, with a 3 m margin before unloading. The GPU still chooses which geometry to draw within resident pages.

The shell spans 4,729–5,061 instances. The compact recipe is separate from the expanded rendering buffers. The inspection walker also constructs all furnishings once for collision checks. Renderer counts below are software Vulkan readbacks. Hardware timing and production player traversal remain unverified.

| Entrance | Resident instances | Pages including shell | Page bytes | Camera triangles | Shadow triangles |
|---|---:|---:|---:|---:|---:|
| garden-hall | 5,062 | 2 | 857,720 | 60,984 | 117,872 |
| assembly | 4,903 | 2 | 819,596 | 55,356 | 110,956 |
| reliquary | 4,896 | 2 | 828,224 | 60,864 | 117,140 |
| repository | 5,463 | 2 | 926,060 | 62,604 | 118,848 |
| sanctum | 4,777 | 2 | 802,196 | 56,972 | 112,668 |

The route survey checks both sides of the site with every furnishing present. Set `MAYBRAID_ECLIPSE_STRIDES=1` to follow short steps along the full routes on every seed. Without it, the extended suite probes treads, landings and intermediate positions. The regular suite walks eight representative sites.

```sh
MAYBRAID_ECLIPSE_STRIDES=1 cargo test --locked -p urbanization-developments --lib eclipse_corpus -- --ignored --nocapture
cargo test --locked -p maybraid-world-playground --example quarters eclipse
```
