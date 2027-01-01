# Orra · Rain Court

[![The three forked crowns above the rain court](orra-crown.webp)](orra-crown.webp)

The three original crowns are visible from the red road again. The tallest stands on the far side of the pool. The two smaller crowns flank the marble arch. Follow the water under the arch, then turn left or right to climb to the aqueduct.

[Gate detail](#gate-detail) · [Same cameras](#same-cameras) · [Walk through Orra](#walk-through-orra) · [Compare seeds](#compare-seeds) · [Routes and cost](#routes-and-cost)

## Gate detail

Both images below are crops of the procession view on seed 73. The camera stands on the red road, about 50 metres from the arch. The two strands of turquoise sit further back, on either side of the rain chain.

| Previous pass | Restored detail |
| --- | --- |
| [![Empty settings and missing pegs](gate-before.webp)](gate-before.webp) | [![The rain chain, eight jewels and projecting timbers](gate-after.webp)](gate-after.webp) |

The previous pass dropped the small stones, pegs and chain links at 42 m while their larger settings stayed visible. The [gate](../../../maybraid/world/layers/urbanization/developments/src/quarters/cistern.rs) now groups each row of pegs, each strand and the chain. The renderer gives these groups and the arch inlays the same 96 m range as the larger façade pieces. The geometry and floor plans are unchanged. [The regression test](../../../maybraid/world/playground/examples/quarters/lod/tests.rs) checks the procession view on first approach.

## Same cameras

Both columns use seed 73, the same valley, sky phase, lens and camera positions. Select any image for a larger view. The [intermediate study](https://github.com/ramate-io/maybraid/blob/decf52bda7bc2a9ba0ad0e444faa139682876772/profiling/urbanization/orra/README.md#same-cameras) records the gate before the crowns were restored.

| Original town | Revised rain court |
| --- | --- |
| [![Earlier procession](old-races.webp)](old-races.webp) | [![The crowns above the marble arch](races.webp)](races.webp) |
| [![Earlier skyline](old-orra.webp)](old-orra.webp) | [![Split vaults over the rain courts](orra.webp)](orra.webp) |
| [![Earlier alley](old-gutter.webp)](old-gutter.webp) | [![Water and a raised street run side by side](gutter.webp)](gutter.webp) |
| [![Earlier gate from the stair](old-steps.webp)](old-steps.webp) | [![The arch at the top of the steps](steps.webp)](steps.webp) |
| [![Earlier inlay](old-veins.webp)](old-veins.webp) | [![Original marble and tesserae](veins.webp)](veins.webp) |
| [![Earlier street seen from above](old-court.webp)](old-court.webp) | [![The two rows of inner galleries](court.webp)](court.webp) |
| [![Earlier east bank](old-kilns.webp)](old-kilns.webp) | [![Upper walks on the east bank](kilns.webp)](kilns.webp) |
| [![Earlier measuring pool](old-well.webp)](old-well.webp) | [![Openings on either side of the pool](well.webp)](well.webp) |

The previous town had 68 narrow buildings. This pass uses **30 deeper houses, each with a workshop and a home**. The wider plots make room for a through passage, a private stair and a rain court open to the sky. This trades shopfront density for connected interiors.

## Walk through Orra

On seed 73, enter the second workshop on the west bank, counting from the end of the road farthest from the gate. Climb the stair at the rear. Cross the bedroom landing to the bridge over the side canal. Turn toward the gate on the far gallery, cross back through the sixth house, then descend to the street.

| Street and workshop | Above the shop |
| --- | --- |
| [![The open cross street](orra-cross.webp)](orra-cross.webp) | [![Raised crossing](orra-bridge.webp)](orra-bridge.webp) |
| [![Folded cloth on the counter](orra-counter.webp)](orra-counter.webp) | [![A shared meal or a ledger](orra-home.webp)](orra-home.webp) |
| [![The pool in the house](orra-court.webp)](orra-court.webp) | [![The upper gallery](orra-gallery.webp)](orra-gallery.webp) |

[Look along the side channel toward its branch.](orra-branch.webp)

The three rain catchers share the same forked profile. Their spread changes with the width of each tower. The smaller ribs have their original pointed tips and rows of timber pegs. Glazed panels and brass lamps rise with the stairs inside each wing.

| The crowns and stairs | The aqueduct |
| --- | --- |
| [![Split terracotta vanes](orra-vanes.webp)](orra-vanes.webp) | [![Walk along the aqueduct](orra-high.webp)](orra-high.webp) |
| [![Stairs to the aqueduct](orra-climb.webp)](orra-climb.webp) | [![Tile and brass beside the stairs](orra-sills.webp)](orra-sills.webp) |

| At the front counter | At the back of the home |
| --- | --- |
| [![Shop from its threshold](orra-shop.webp)](orra-shop.webp) | [![Sleeping bay](orra-rest.webp)](orra-rest.webp) |

## Compare seeds

Each bank has a cross street after the second, third or fourth workshop. A narrow channel follows that street between the houses. Above it, the street galleries continue across the break. A second channel runs lengthwise between the rows. Two of three possible bridges cross it. The outside street rises by three to five steps, and the corresponding upper bridges climb the same amount.

| Seed 73 | Seed 114 |
| --- | --- |
| [![Plan 73](orra-map.webp)](orra-map.webp) | [![Plan 114](114-orra-map.webp)](114-orra-map.webp) |
| [![Canal 73](gutter.webp)](gutter.webp) | [![Canal 114](114-gutter.webp)](114-gutter.webp) |
| [![Bridge 73](orra-bridge.webp)](orra-bridge.webp) | [![Bridge 114](114-orra-bridge.webp)](114-orra-bridge.webp) |
| [![Street 73](races.webp)](races.webp) | [![Street 114](114-races.webp)](114-races.webp) |
| [![Skyline 73](orra.webp)](orra.webp) | [![Skyline 114](114-orra.webp)](114-orra.webp) |

| Seed and bank | Cross street after house | Bridges at houses | Street rise |
| --- | ---: | --- | ---: |
| 73 west | 2 | 2 and 6 | 0.64 m |
| 73 east | 2 | 2 and 6 | 0.48 m |
| 114 west | 3 | 4 and 6 | 0.80 m |
| 114 east | 4 | 2 and 4 | 0.48 m |

House numbers start at one. The [survey CSV](Survey.csv) uses zero-based bridge indices. The gate, street axis, number of houses and basic floor plan stay fixed. Vault height, stair side, trade, bed placement and the offset of each bank can vary.

## Routes and cost

The [geometry tests](../../../maybraid/world/layers/urbanization/developments/src/quarters/rain/checks.rs) sample the furnished layouts for a walker 70 cm wide and 1.8 m tall. They cover the street approaches, shop passages, every stair tread, home landings, four galleries, four upper bridges, the court and the aqueduct. Across 512 seeds that covers 30,720 occupied floors and 367 combinations of cross streets, bridge pairs and rises.

These are geometry probes. They skip hanging sails and do not simulate player movement, crowds or camera collision. Water levels are static. The quarter is a playground study.

The [plan](../../../maybraid/world/layers/urbanization/developments/src/quarters/rain.rs) stores a four-byte seed. A two-byte address specifies the house and level. The exterior keeps its stairs, roofs, bridges and stalls. The CPU selects up to eight rooms within 15 m, retaining previous pages out to 19 m when space permits. The [renderer](../../../maybraid/world/playground/examples/quarters/lod/catalog.rs) uses shared geometry and GPU visibility selection. The five roof profiles have two resolutions. The coarser one uses half the sections.

The previous seed 73 capture placed 13,054 parts. The new exterior has 4,864 instances. Furnishing all 60 floors at once would raise that to 7,173. With the eight largest floors it reaches 5,230. Both the reduced building count and the room selection contribute to the change. Across all seeds the peak bound was **5,253 instances, or 252,432 logical bytes including lamps**. The logical bound excludes allocation overhead and GPU buffers.

[GPU samples](Buffers.csv) were captured with software Vulkan. They exclude terrain and vegetation. The template cache grows during each capture run. Each seed starts a fresh run. Shadow triangles are counted before cascade draws. Hardware frame time remains unmeasured.

| Seed 73 | Resident instances | Page bytes | Template bytes | Camera triangles | Shadow triangles |
| --- | ---: | ---: | ---: | ---: | ---: |
| Procession | 5,168 | 1,053,056 | 1,602,008 | 195,806 | 394,216 |
| Skyline | 4,864 | 979,392 | 1,602,008 | 264,264 | 273,986 |
| Canal | 5,172 | 1,053,616 | 1,602,008 | 194,502 | 348,278 |
| Bridge | 5,172 | 1,053,616 | 1,602,008 | 44,100 | 345,530 |
| Cloth counter | 5,172 | 1,053,616 | 1,602,008 | 165,868 | 383,024 |
| Home | 5,172 | 1,053,616 | 1,602,008 | 67,348 | 369,618 |
| Stair lights | 4,864 | 979,392 | 1,602,008 | 34,558 | 304,298 |
| Aqueduct | 4,935 | 995,852 | 1,602,008 | 185,052 | 293,508 |

From the red road, the camera selects 195,806 triangles, up from 186,426 in the [previous capture](https://github.com/ramate-io/maybraid/blob/9792ed2276a2f5f2e0c2196ad6cbdc0c267e6f76/profiling/urbanization/orra/Buffers.csv). Both runs have 5,168 resident instances. The extra triangles come from drawing details already in memory.

The home is a useful shadow test. Only 67,348 camera triangles remain in that view, while the light still selects 369,618 triangles across the district. The gallery and workshop doors stay open, so a future culling test should check the shadows visible through them.


### Reproduce

```sh
cargo test --locked -p maybraid-world-playground -p urbanization-developments -p building-shaders --lib --example quarters
cargo test --locked -p urbanization-developments --lib orra_corpus -- --ignored --nocapture
export MAYBRAID_QUARTER_AUDIT=1 MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56
export MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy
cargo run --locked -p maybraid-world-playground --example quarters -- /tmp/orra73 73 races orra gutter orra-crown orra-bridge orra-gallery orra-counter orra-home orra-court orra-high orra-vanes well veins steps kilns court orra-cross orra-branch orra-map orra-sills orra-climb orra-rest orra-shop
cargo run --locked -p maybraid-world-playground --example quarters -- /tmp/orra114 114 races orra orra-map orra-bridge gutter
```
