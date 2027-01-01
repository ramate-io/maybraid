# Black Weir across three seeds

[Compare GPU detail in Black Weir and three Loom Gate plans](GPU.md)

Follow the market. In **73** it faces the exchange, with a covered bridge five storeys above the quay. In **114** it moves upstream to the opposite bank, across from the dye house. In **0** it faces the exchange again, but the high crossing is gone. The upper route now leads to the inn. To enter the exchange you have to return to street level.

The canal, split headworks, five footbridges and twenty inhabited towers give Black Weir its identity. The seed changes the route through the district, the trades along it and which rooms open onto the bridges.

## Read the plans

All three maps use the same scale. The headworks are at the top. Pale lines follow the street, gold crosses above it and turquoise follows the raised walks along the canal. A number on a link gives its height in storeys above the street. On a bridge over a footpath, the upper route is drawn on top. Select a map to enlarge it.

| Seed 73 | Seed 114 | Seed 0 |
| --- | --- | --- |
| [![Ground and upper routes, seed 73](seeds/plan-73.png)](seeds/plan-73.png) | [![Ground and upper routes, seed 114](seeds/plan-114.png)](seeds/plan-114.png) | [![Ground and upper routes, seed 0](seeds/plan-0.png)](seeds/plan-0.png) |

| Seed | Occupied levels | Walk from the pump | Middle footbridge | West workshop bridge |
| --- | ---: | --- | --- | --- |
| 73 | 109 | West bank to the inn | Upstream alley | Survey office to foundry |
| 114 | 104 | East bank to the market | Dye house to market | Clockmaker to foundry |
| 0 | 108 | No raised walk from the pump. Start across the channel at the archive. | Downstream alley | Glassworks to signal house |

## On the water

The camera stands on the middle footbridge and looks toward the same point above the falls. In 73 the view starts between the towers. In 114 the camera is under the middle gallery. In 0 it starts on the downstream approach.

| Seed 73 | Seed 114 | Seed 0 |
| --- | --- | --- |
| [![From the middle footbridge, seed 73](seeds/avenue-73.webp)](seeds/avenue-73.webp) | [![From the middle footbridge, seed 114](seeds/avenue-114.webp)](seeds/avenue-114.webp) | [![From the middle footbridge, seed 0](seeds/avenue-0.webp)](seeds/avenue-0.webp) |

### West quay

The camera stays in the same place for all three shots. Compare the position of the nearest balcony and the height of the gallery above the pump.

| Seed 73 | Seed 114 | Seed 0 |
| --- | --- | --- |
| [![Looking upstream from the west quay, seed 73](seeds/quay-73.webp)](seeds/quay-73.webp) | [![Looking upstream from the west quay, seed 114](seeds/quay-114.webp)](seeds/quay-114.webp) | [![Looking upstream from the west quay, seed 0](seeds/quay-0.webp)](seeds/quay-0.webp) |

### Workshop street

The camera follows the west street at the same distance from the headworks. In 0 the bridge moves to the far end. Watch the varying setbacks of the shops on the left.

| Seed 73 | Seed 114 | Seed 0 |
| --- | --- | --- |
| [![West workshop street, seed 73](seeds/lane-73.webp)](seeds/lane-73.webp) | [![West workshop street, seed 114](seeds/lane-114.webp)](seeds/lane-114.webp) | [![West workshop street, seed 0](seeds/lane-0.webp)](seeds/lane-0.webp) |

### Skyline

The camera, field of view and sun are fixed. The downstream gallery is present only in 73. In 114 and 0 more of the water is visible between the towers.

| Seed 73 | Seed 114 | Seed 0 |
| --- | --- | --- |
| [![Fixed skyline view, seed 73](seeds/skyline-73.webp)](seeds/skyline-73.webp) | [![Fixed skyline view, seed 114](seeds/skyline-114.webp)](seeds/skyline-114.webp) | [![Fixed skyline view, seed 0](seeds/skyline-0.webp)](seeds/skyline-0.webp) |

## A workshop in two districts

| Black Weir · 3.6 m storeys | Loom Gate · 3.8 m storeys |
| --- | --- |
| [![Slate weaving room in Black Weir](seeds/weir-loom.webp)](seeds/weir-loom.webp) | [![Cast walls and jade loom in Loom Gate](seeds/loom-workshop.webp)](seeds/loom-workshop.webp) |

The [hall](../../../maybraid/world/layers/urbanization/developments/src/quarters/hall.rs) supplies a 20 × 12.6 m shell, stairs and landings, partitions, guards and work lights. Both districts use the same [loom and cloth rack](../../../maybraid/world/layers/urbanization/developments/src/quarters/textiles.rs). In [Loom Gate](../../../maybraid/world/layers/urbanization/developments/src/quarters/modern/loom.rs) the west workshop has lime walls, a jade loom, a screened store above and the original court silhouette. Its stair has 22 risers instead of 20. Keeping each tread 30 cm deep reduces the intermediate landing from 2.2 to 1.9 m.

## What the seed controls

- The [plan](../../../maybraid/world/layers/urbanization/developments/src/quarters/weir/plan.rs) chooses plots, alleys, crossings, storey counts and linked pairs of landings. Each pair controls both doorways and the connecting deck. Aligned plots share a datum. Bounded spacing reserves the paths before the facade is built.
- A separate shuffle assigns twenty different trades. The pump and archive stay at the head of the canal. The market, exchange, inn and dye house trade places on the other four waterfront plots.
- The [rooms](../../../maybraid/world/layers/urbanization/developments/src/quarters/weir/rooms.rs) can reverse the stair and work bays, change the sequence of work and storage, and open or screen the upper rooms. The pump keeps its double-height machinery well. A separate facade pass varies the cuts, colours and heights without moving a doorway.
- The generator retains two banks, ten towers per bank, one standard hall footprint and front-centred entrances. A branching canal or an L-shaped house would need another layout rule.

## Size and loading

The plan measured **419 bytes** on this 64-bit build, including capacity for seven links. This excludes the owning pointer, allocator overhead, geometry and scene state. A two-byte address identifies a tower and level within that plan. The mesh reference path expands the nearest eligible floors within 16 m and retains them through 20 m, up to 16 floors at once.

| Seed 73, starting with an empty selection | Detailed floors | Instances | District entities | Instance and light bytes |
| --- | ---: | ---: | ---: | ---: |
| Skyline | 0 | 3,131 | 3,132 | 150,288 |
| Middle gallery | 6 | 3,774 | 3,793 | 181,440 |
| Pump floor | 5 | 3,582 | 3,598 | 172,176 |
| Pump inspection walk | 11 | 4,076 | 4,110 | 196,176 |

Reference counts follow the [example spawner](../../../maybraid/world/playground/examples/quarters.rs). Count one district root, one entity per instance and three per detailed floor for its root and lights. Terrain and separately planted palms are excluded. These figures describe the mesh reference path. The [GPU comparison](GPU.md#measured-costs) measures the new default, including uploads, draw counts and separate detail ranges within the pump hall.

## Verification

The [tests](../../../maybraid/world/layers/urbanization/developments/src/quarters/weir/tests.rs) cover seeds 0 through 511. They produced 95–118 furnished levels, 16 different sets of connected tower pairs and all 12 ordered trade pairings on the middle quay. Including the landing levels gives 454 distinct bridge layouts. The downstream gallery appears in 267 plans. The largest base plus 16 heaviest floors used 252,864 bytes of instance and lamp records, below 256 KiB.

The extended walk checks support and clearance for a 70 cm wide, 1.8 m tall probe. It covers streets, both approaches to the work bay, all entrances, bridge ends, landings and 873,100 stair treads across those seeds. Suspended cloth and separately planted palms are outside the check. Gameplay traversal with the physics controller remains unverified.

```sh
cargo test --locked -p urbanization-developments --lib quarters::weir
cargo test --locked -p urbanization-developments --lib walk_seed_corpus -- --ignored
cargo test --locked -p maybraid-world-playground --example quarters
MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low \
MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_SKY_PHASE=0.56 \
cargo run --locked -p maybraid-world-playground --example quarters -- \
  out/73 73 weir-avenue weir-quay weir-lane weir-skyline weir-loom loom-workshop weir-span
```

[Earlier fixed layout](Walk.md) · [Original exterior](README.md) · [Art direction](https://github.com/ramate-io/maybraid/issues/1753)
