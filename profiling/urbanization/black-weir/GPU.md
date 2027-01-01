# Black Weir and Loom Gate

> This comparison records the [four-room revision](https://github.com/ramate-io/maybraid/tree/dbdf051a706bef67d89d25225be3f7461c4cdb60). See [Inside Loom Gate](../loom-gate/README.md) for the full court, eight-floor working set and updated measurements.

**Review seed 73 at the same camera positions, then follow the weaving house through three plans.** The two districts now share a GPU detail selector in the quarters example. Black Weir keeps the wheel visible through both levels of the pump hall. Loom Gate keeps its sagging cloth, hems and window surrounds in the distant silhouette.

From the skyline, Black Weir goes from **3,132 district entities to 68** and Loom Gate from **3,241 to 54**. The district root, material owners, active room roots and lights count here. Independently planted groves and terrain have their own budgets. Frame times still need a hardware test.

## Matched views

Seed 73, 1280 × 800, native materials, sky phase 0.56, low shadows and proxy canopy shadows. The reference uses the previous mesh path, including its 16/20 m floor selection in Black Weir and all four furnished spaces in Loom Gate. The right column uses the GPU path. Select any image to enlarge it.

### Black Weir skyline

Thin bands on distant towers recede. Check the jagged outline and all five crossings.

| Reference | GPU detail selection |
| --- | --- |
| ![Black Weir skyline before](gpu/weir-skyline-before.webp) | ![Black Weir skyline after](gpu/weir-skyline.webp) |

### Canal approach

Follow the lit truss, woven hem and cascade. Small props disappear from the opposite side of the canal.

| Reference | GPU detail selection |
| --- | --- |
| ![Canal approach before](gpu/weir-avenue-before.webp) | ![Canal approach after](gpu/weir-avenue.webp) |

### Inspection walk

Check that the upper guard and wheel teeth stay aligned.

| Reference | GPU detail selection |
| --- | --- |
| ![Inspection walk before](gpu/weir-inspection-before.webp) | ![Inspection walk after](gpu/weir-inspection.webp) |

### Pump floor

The wheel and spokes stay visible farther away than the teeth and water gauges. Moving down from the inspection walk reused all fifteen floor pages.

| Reference | GPU detail selection |
| --- | --- |
| ![Pump floor before](gpu/weir-pump-before.webp) | ![Pump floor after](gpu/weir-pump.webp) |

### Loom Gate skyline

Look at the forked windows and the suspended cloth. The small leaves in the low planters drop away.

| Reference | GPU detail selection |
| --- | --- |
| ![Loom Gate skyline before](gpu/loom-skyline-before.webp) | ![Loom Gate skyline after](gpu/loom-skyline.webp) |

### Palm walk

The red runner should retain its gold hem and deep belly. Watch for gaps between the gate and the cloth.

| Reference | GPU detail selection |
| --- | --- |
| ![Palm walk before](gpu/loom-avenue-before.webp) | ![Palm walk after](gpu/loom-avenue.webp) |

### Weaving house

Compare the shuttle, threads, lighting and the turn into the stair bay.

| Reference | GPU detail selection |
| --- | --- |
| ![Weaving house before](gpu/loom-workshop-before.webp) | ![Weaving house after](gpu/loom-workshop.webp) |

### Office

Look through the screens, then check the model on the desk and the balcony beyond.

| Reference | GPU detail selection |
| --- | --- |
| ![Office before](gpu/loom-office-before.webp) | ![Office after](gpu/loom-office.webp) |

## The weaving house moves

The two banks of palms and the unequal gate pylons anchor every plan. The [planner](../../../maybraid/world/layers/urbanization/developments/src/quarters/modern/loom/plan.rs) chooses one of six workshop frontages, turns the door toward the palms and places the dye bath along the same stretch of street. The palms leave a gap at the door. The office and apartment can exchange sides. The outer row can pull back, close in or give up a tower for a drying yard.

![Three plans showing the weaving house, drying yard, office, apartment and bath](gpu/plan.svg)

The entrance is at the bottom. Blocks mark plot centres and uses. They omit facade angles and overhangs.

| 73 · West, near the gate | 114 · East, near the entrance | 0 · East, middle bay |
| --- | --- | --- |
| ![Seed 73 skyline](gpu/loom-skyline.webp) | ![Seed 114 skyline](gpu/114-skyline.webp) | ![Seed 0 skyline](gpu/0-skyline.webp) |
| ![Seed 73 avenue](gpu/loom-avenue.webp) | ![Seed 114 avenue](gpu/114-avenue.webp) | ![Seed 0 avenue](gpu/0-avenue.webp) |

### The drying yard

A tower plot behind the shop can open to the sky. Two bronze-edged troughs flank a clear aisle. Madder and indigo lengths hang low over the water while jade cloth shades the route between them. A pair of hand wheels at each trough connects to the rollers. The support cables terminate at the corners of the hanging cloth. The same surface defines the hems on the avenue runners.

![Seed 0, drying yard from the side street](gpu/0-yard.webp)

| 114 · Between the troughs | 0 · Winding wheel |
| --- | --- |
| ![Central aisle from the back of the yard](gpu/114-aisle.webp) | ![Winding wheel and return cables](gpu/0-winch.webp) |

Seed 73 preserves the original layout. The variants change the location and spacing of buildings within two rows. At this stage they shared one gate, one main walk and four fitted spaces. The other tower storeys were exterior shells.

## Loading distances

| Layer | Enter | Retain through | Rule |
| --- | ---: | ---: | --- |
| Shell | Site placement | Site retirement | Main masses, broad decks, windows, mantles, borders and yard supports |
| Architectural detail | 96 m | 120 m | Longer rails, shutters and intermediate pieces |
| Fine trim | 42 m | 52.5 m | Small fasteners, planter foliage and fine ornament |
| Resident room pages | 24 m | 28 m | CPU, up to 16 nearest Black Weir floors or 4 Loom Gate spaces |
| Circulation and pump assembly | 24 m | 30 m | Stairs, guards and the two-level governor |
| Room layout | 16 m | 20 m | Work areas and screens |
| Fittings | 12 m | 15 m | Furniture, looms, racks and stocks |
| Instruments | 8 m | 10 m | Gauge bars and wheel teeth |

The [catalog](../../../maybraid/world/playground/examples/quarters/lod/catalog.rs) uses form and dimensions for exterior pieces. Inside, the generator marks assemblies by purpose. Each assembly shares a bounding box across finishes. Distance is measured to the nearest point on the box. Leaving the CPU working set overrides the GPU ranges. A 30 m retention band cannot force an evicted floor back into memory.

The [compute shader](../../../maybraid/world/playground/examples/quarters/lod/select.wesl) chooses one mesh per selected instance. For curved forms, it switches to a cheaper template below one pixel of estimated silhouette error and restores the fine template above 1.2 pixels. This estimate uses the lens, viewport and projected depth. It is a heuristic. The camera list drops off-screen instances and the caster list retains them for shadows. The render command also rejects whole batches outside individual pass frusta.

## Measured costs

Software Vulkan, seed 73, in capture order within each district. The first view starts cold. Subsequent views retain caches. The inspection-to-pump move uploads only the **64-byte view record**. A cold arrival at the same pump has a different cost.

| View | Rooms | ECS | Resident parts | Camera parts | Camera triangles | Colour draws | Shadow draws | Upload B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| loom-skyline | 0 | 54 | 2,137 | 963 | 163,044 | 147 | 222 | 1,007,432 |
| loom-avenue | 2 | 106 | 3,088 | 989 | 146,756 | 249 | 1,028 | 486,552 |
| loom-fins | 4 | 126 | 3,231 | 744 | 113,672 | 180 | 732 | 15,472 |
| loom-workshop | 3 | 122 | 2,846 | 294 | 22,700 | 81 | 784 | 64 |
| loom-office | 3 | 122 | 2,846 | 994 | 100,588 | 198 | 943 | 64 |
| loom-apartment | 1 | 117 | 2,522 | 1,161 | 171,240 | 212 | 793 | 24,864 |
| weir-skyline | 0 | 68 | 3,131 | 1,272 | 47,296 | 78 | 121 | 365,472 |
| weir-avenue | 16 | 163 | 4,787 | 1,693 | 51,184 | 151 | 1,343 | 374,608 |
| weir-lane | 16 | 171 | 4,661 | 1,509 | 34,476 | 234 | 1,476 | 77,192 |
| weir-inspection | 15 | 172 | 4,529 | 826 | 16,132 | 167 | 1,269 | 57,688 |
| weir-pump | 15 | 172 | 4,529 | 1,197 | 23,432 | 169 | 1,215 | 64 |
| weir-loom | 8 | 156 | 3,815 | 524 | 7,684 | 101 | 697 | 43,616 |
| weir-crossing | 16 | 180 | 4,591 | 933 | 28,212 | 48 | 1,211 | 98,488 |
| weir-span | 16 | 181 | 4,669 | 2,054 | 51,884 | 233 | 1,313 | 72,504 |

The audit reads camera instance and triangle counts from the indirect arguments before rasterization. Each colour submission has a matching depth submission in this run. Shadow submissions sum the cascades. Draw counts include empty indirect calls. For example, the canal approach submits 151 colour draws for 134 nonempty camera batches. **Shadow submission remains expensive** at 1,476 calls in the lane. There is no occlusion or portal culling.

| View | Page buffers B | Cached mesh templates B | Nonempty camera batches | Caster instances |
| --- | ---: | ---: | ---: | ---: |
| weir-skyline | 582,684 | 110,560 | 53 | 1,278 |
| weir-avenue | 883,036 | 378,968 | 134 | 3,743 |
| weir-inspection | 838,580 | 385,688 | 85 | 3,809 |
| weir-pump | 838,580 | 385,688 | 138 | 3,761 |
| loom-skyline | 494,772 | 828,176 | 72 | 967 |
| loom-avenue | 671,136 | 1,254,304 | 101 | 2,092 |
| loom-workshop | 623,640 | 1,261,024 | 59 | 2,142 |
| loom-office | 623,640 | 1,261,024 | 132 | 2,692 |

Each input instance uses 48 bytes for position, scale, rotation and two indices. Pages also include 32-byte bounds, 4-byte history per instance, batch metadata, draw arguments and two output lists with room for either mesh choice. Templates and material owners stay cached until district retirement. A room page is released when it leaves the working set. The earlier [256 KiB budget](Seeds.md#size-and-loading) covers logical instances and lights. The actual GPU allocation is larger.

Page and template figures count buffer contents. Uploads count new district geometry, metadata, initialized arguments and the view record. They exclude renderer overhead, the 512 KiB site map, material and light resources, proxy mesh, audit readback and GPU-local copies. With an unchanged view and resident set the selector skips dispatch and upload. The audit is opt-in.

## Checks and limits

- In the eight image pairs, up to 1.26% of pixels changed by more than 20 levels of mean absolute RGB difference on a 0–255 scale. This compares original captures before WebP encoding. It includes incidental changes in background terrain, lighting and foliage. It does not measure animation or popping.
- The tests reconstruct all four Loom Gate spaces from their recipes, check batch capacities and bounds, and verify that the pump assembly spans the upper landing. They sweep 512 Loom Gate seeds and check the approach, stairs and yard aisle for all six workshop sites with and without a yard. Black Weir has a separate 512-seed route sweep.
- This is a single-camera prototype for axis-aligned sites in the [quarters example](../../../maybraid/world/playground/examples/quarters.rs). Production [HCSG ownership](LOD.md#what-hcsg-should-own), controller traversal, hardware timings and a continuous moving-camera test remain open. Structural collision should stay independent of view selection. The CPU keeps plan addresses and admits pages. The GPU chooses visual detail within them. Unsupported adapters retain the mesh path.

## Reproduce

Run the same command with `MAYBRAID_QUARTER_REFERENCE=1` and a different output directory for reference images. Replace seed 73 with 114 or 0 and request `loom-skyline loom-avenue loom-yard loom-winch loom-aisle loom-workshop` for the other plans.

```sh
MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56 MAYBRAID_SHADOWS=low \
MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_QUARTER_AUDIT=1 \
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/quarter-gpu 73 loom-skyline loom-avenue loom-fins loom-workshop \
  loom-office loom-apartment weir-skyline weir-avenue weir-lane \
  weir-inspection weir-pump weir-loom weir-crossing weir-span
```
