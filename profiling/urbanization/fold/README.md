# The Fold · Above the launch trench

**[Next pass · Split field](Split.md)** compares the launch blades, flared terraces and open winch frames against this design.

On seed 73, enter the west bank at the second arch from the south. Turn into a residential stair and climb four floors. Take the gallery back to the arch and cross above the rail. At the opposite end you can step straight into a freight hall. Follow the east gallery north for 52 metres to find the return bridge.

[Walk the district](#walk-the-district) · [Compare plans](#compare-plans) · [Survey](#survey) · [Room catalog](#room-catalog)

## Same cameras, seed 73

| Earlier | Revised |
| --- | --- |
| [![Earlier terraces](old-terrace.webp)](old-terrace.webp) | [![Shaded terraces](terrace.webp)](terrace.webp) |
| [![Earlier trench](old-rail.webp)](old-rail.webp) | [![The flight line](rail.webp)](rail.webp) |
| [![Earlier living room](old-loft.webp)](old-loft.webp) | [![Shared table](loft.webp)](loft.webp) |
| [![Earlier skyline](old-fold.webp)](old-fold.webp) | [![Banks and hoist drums](fold.webp)](fold.webp) |
| [![Earlier launch coils](old-lifts.webp)](old-lifts.webp) | [![New crossings](lifts.webp)](lifts.webp) |

The half-round window stays open. Each household shades two bays with cloth, with a glazed planter on the opposite sill. Bronze edges catch the light along the cast floor plates. The cloth, sills and supports belong to the exterior so the windows keep their character when the furniture unloads.

The shared table camera follows the floor, which moved down 36 cm to meet the street. The other four cameras keep the original positions. Both sets use the same seed, valley, sky phase and shadow settings.

## Walk the district

| On foot | |
| --- | --- |
| [![The stair turns](fold-stairs.webp)](fold-stairs.webp) | [![The covered gallery](fold-gallery.webp)](fold-gallery.webp) |
| [![Looking across the launch trench](fold-crossing.webp)](fold-crossing.webp) | [![Crossing on seed 114](114-fold-crossing.webp)](114-fold-crossing.webp) |

Each apartment tower has a return stair. Eleven treads lead to a half landing, then eleven more to the next home. Two of the four launch arches carry pedestrian crossings. The approaches narrow to fit between the curved terraces. The bridge widens above the trench. The other two arches carry the launch equipment.

All 18 freight towers open at street level and again at the gallery. The hoists are static. To move between the two working levels, use a residential stair. Each bank has three pairs of halls with connecting doors on both levels.

| Coil repair | Sailmakers |
| --- | --- |
| [![Bronze coils on the spindle](fold-coils.webp)](fold-coils.webp) | [![Sails under tension](fold-sailmakers.webp)](fold-sailmakers.webp) |
| **Dispatch** | **Stores** |
| [![Dispatch ledgers](fold-dispatch.webp)](fold-dispatch.webp) | [![Vessels in the store](fold-stores.webp)](fold-stores.webp) |

## Compare plans

| Seed 73 · 78 homes | Seed 114 · 89 homes |
| --- | --- |
| [![Seed 73 plan](plan-73.png)](plan-73.png) | [![Seed 114 plan](plan-114.png)](plan-114.png) |
| [![Seed 73 overhead](fold-plan.webp)](fold-plan.webp) | [![Seed 114 overhead](114-fold-plan.webp)](114-fold-plan.webp) |
| [![The trench on 73](rail.webp)](rail.webp) | [![The trench on 114](114-rail.webp)](114-rail.webp) |
| [![The gallery on 73](fold-gallery.webp)](fold-gallery.webp) | [![The gallery on 114](114-fold-gallery.webp)](114-fold-gallery.webp) |

The mint lines show where you can cross on foot. The gold lines connect pairs of freight halls. Dashed lines mark the remaining coils. Residential floor counts are printed inside the terraces. These are connection diagrams, with north at the top.

| Seed | Gallery above street | Steps up | Distance between crossings | Furnished floors |
| --- | ---: | ---: | ---: | ---: |
| [73](plan-73.png) | 16.4 m | 88 | 52 m | 114 |
| [114](plan-114.png) | 24.6 m | 132 | 26 m | 125 |
| [0](plan-0.png) | 20.5 m | 110 | 78 m | 113 |
| [17](plan-17.png) | 20.5 m | 110 | 26 m | 117 |

The seed changes which spans carry pedestrians, the deck height, paired doors, stack heights, open sleeping bays, shade and trade assignments. The building sites and trench alignment stay fixed. The greatest remaining repetition is in the long straight gallery and the shared workshop footprint. The tallest climb is worth playtesting before settling on lift behavior.

## Survey

The [512 layouts](Survey.csv) had 105–130 furnished floors each, 60,617 in total. There were 374 distinct combinations of gallery height, bridge positions and side doors, counting neither tower heights nor furnishings. In the CSV, towers run south to north. Bit zero of each bank’s link mask joins the first two halls, bit one joins the second and third, and so on.

The [route tests](../../../maybraid/world/layers/urbanization/developments/src/quarters/fold/checks.rs) expand all furnishings and sample routes for a 70 cm wide, 1.8 m tall walker. They check the trench approaches, both galleries, both crossings, the side doors, every stair tread and landing, and routes into every work area and home. A separate check reserves ten metres across the flight line up to a height of 16 m from the trench datum beneath the four coils.

These checks use geometry bounds. They do not run a player controller or simulate moving hoists, ship physics, crowds or camera collision.

## Room catalog

The [generator](../../../maybraid/world/layers/urbanization/developments/src/quarters/fold.rs) stores a 20-byte district plan and uses two-byte room addresses. There is one exterior page. The CPU selects up to eight room pages within 18 m, retaining previous pages out to 22 m when space permits. The [playground renderer](../../../maybraid/world/playground/examples/quarters/lod.rs) uses the shared GPU selection path for visibility and mesh detail on supported devices. The fallback uses the same room recipes.

For seed 73 the exterior has 3,877 instances. Expanding every room would give 10,276. The shell plus the eight largest rooms comes to 4,459 instances or 214,416 logical bytes with a conservative allowance for lights. Across all 512 seeds the maximum was 4,955 instances or 238,224 bytes. This allowance excludes templates, GPU buffers, allocations and scene overhead.

[Measured GPU buffers](Buffers.csv) for the seed 73 capture follow. These are software Vulkan samples from the playground. The template cache grows as the camera enters new rooms. Shadow triangles count selected geometry before cascade draws. The totals exclude the terrain, grove renderer and other scene resources. They do not measure frame rate.

| View | Resident instances | Page bytes | Template bytes | Camera triangles | Shadow triangles |
| --- | ---: | ---: | ---: | ---: | ---: |
| Skyline | 3,877 | 745,572 | 774,464 | 338,088 | 338,320 |
| Trench | 4,254 | 831,256 | 774,464 | 350,524 | 397,712 |
| Terraces | 4,383 | 862,764 | 774,464 | 156,040 | 416,776 |
| Shared table | 4,356 | 855,568 | 774,464 | 190,256 | 452,912 |
| Gallery | 4,351 | 857,580 | 917,976 | 201,368 | 443,276 |
| Coil repair | 4,319 | 851,020 | 1,009,576 | 24,124 | 429,048 |

The coil repair view selects around 24,000 camera triangles and 429,000 shadow triangles. The shadow pass selects geometry beyond the camera view. This view is a useful case for measuring the cost of more selective shadow casting on target hardware.

### Reproduce

```sh
cargo test --locked -p maybraid-world-playground -p urbanization-developments -p building-shaders --lib --example quarters
cargo test --locked -p urbanization-developments --lib fold_corpus -- --ignored --nocapture
MAYBRAID_QUARTER_AUDIT=1 MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56 \
MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy \
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/fold 73 terrace rail loft fold fold-gallery fold-coils fold-crossing \
  fold-dispatch fold-stairs fold-sailmakers fold-stores lifts fold-plan
```
