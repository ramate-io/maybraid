# Orra · House of Measures

[![The clock above the rain court](orra-crown.webp)](orra-crown.webp)

From the old red road you can read the city’s water level on the great clock. Follow a channel into a workshop and look for the smaller version on the bench. Beyond the gate, two passages open beside the measuring pool. Each leads to a flight of sixty steps inside the works.

[Same cameras](#same-cameras) · [Walk through Orra](#walk-through-orra) · [Compare seeds](#compare-seeds) · [Routes and cost](#routes-and-cost)

## Same cameras

Both columns use seed 73, the same valley, sky phase, lens and camera positions. Select any image for a larger view.

| Previous town | Clockmakers’ district |
| --- | --- |
| [![Earlier procession](old-races.webp)](old-races.webp) | [![The large dial above the marble arch](races.webp)](races.webp) |
| [![Earlier skyline](old-orra.webp)](old-orra.webp) | [![Split vaults over the rain courts](orra.webp)](orra.webp) |
| [![Earlier alley](old-gutter.webp)](old-gutter.webp) | [![Water and a raised street run side by side](gutter.webp)](gutter.webp) |
| [![Earlier gate from the stair](old-steps.webp)](old-steps.webp) | [![The arch at the top of the steps](steps.webp)](steps.webp) |
| [![Earlier inlay](old-veins.webp)](old-veins.webp) | [![Original marble and tesserae below the works](veins.webp)](veins.webp) |
| [![Earlier street seen from above](old-court.webp)](old-court.webp) | [![The two rows of inner galleries](court.webp)](court.webp) |
| [![Earlier east bank](old-kilns.webp)](old-kilns.webp) | [![Upper walks on the east bank](kilns.webp)](kilns.webp) |
| [![Earlier measuring pool](old-well.webp)](old-well.webp) | [![Openings on either side of the pool](well.webp)](well.webp) |

The previous town had 68 narrow buildings. This pass uses **30 deeper houses, each with a workshop and a home**. The wider plots make room for a through passage, a private stair and a rain court open to the sky. This trades shopfront density for connected interiors.

## Walk through Orra

On seed 73, enter the second workshop on the west bank, counting from the end of the road farthest from the gate. Climb the stair at the rear. Cross the bedroom landing to the bridge over the side canal. Turn toward the gate on the far gallery, cross back through the sixth house, then descend to the street.

| Street and workshop | Above the shop |
| --- | --- |
| [![The open cross street](orra-cross.webp)](orra-cross.webp) | [![Raised crossing](orra-bridge.webp)](orra-bridge.webp) |
| [![Clockmaker’s workbench](orra-clockmaker.webp)](orra-clockmaker.webp) | [![A shared meal or a ledger](orra-home.webp)](orra-home.webp) |
| [![The pool in the house](orra-court.webp)](orra-court.webp) | [![The upper gallery](orra-gallery.webp)](orra-gallery.webp) |

[Look along the side channel toward its branch.](orra-branch.webp)

The needle and counterweight from the [older sector clock](../final/frames/dial.webp) appear above the street and on the workbench. The gate uses a seven-spoke mechanism with a ceramic bearing, a smaller dial and a weighted yoke. The old marble arch and blue-green inlay still frame the threshold.

| Read the measure | Follow the machinery |
| --- | --- |
| [![Local sector clock](dial.webp)](dial.webp) | [![The great wheel and its satellite](orra-bearing.webp)](orra-bearing.webp) |
| [![Inside the reservoir wing](orra-works.webp)](orra-works.webp) | [![The aqueduct walk](orra-high.webp)](orra-high.webp) |

| The service stair | Its driving wheel |
| --- | --- |
| [![Stairs to the aqueduct](orra-climb.webp)](orra-climb.webp) | [![Bearing viewed from the stair](orra-wheel.webp)](orra-wheel.webp) |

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

These are geometry probes. They skip hanging sails and do not simulate player movement, crowds or camera collision. The instruments and water levels are static. The quarter is a playground study.

The [plan](../../../maybraid/world/layers/urbanization/developments/src/quarters/rain.rs) stores a four-byte seed. A two-byte address specifies the house and level. The exterior keeps its stairs, roofs, bridges and stalls. The CPU selects up to eight rooms within 15 m, retaining previous pages out to 19 m when space permits. The [renderer](../../../maybraid/world/playground/examples/quarters/lod/catalog.rs) uses shared geometry and GPU visibility selection. The seven new sweep profiles have two resolutions. The coarser one uses half the sections.

The previous seed 73 capture placed 13,054 parts. The new exterior has 4,905 instances. Furnishing all 60 floors at once would raise that to 7,256. With the eight largest floors it reaches 5,313. Both the reduced building count and the room selection contribute to the change. Across all seeds the peak bound was **5,332 instances, or 256,224 logical bytes including lamps**. The logical bound excludes allocation overhead and GPU buffers.

[GPU samples](Buffers.csv) were captured with software Vulkan. They exclude terrain and vegetation. The template cache grows during each capture run. The four extra interior views start a fresh run. Shadow triangles are counted before cascade draws. Hardware frame time remains unmeasured.

| Seed 73 | Resident instances | Page bytes | Template bytes | Camera triangles | Shadow triangles |
| --- | ---: | ---: | ---: | ---: | ---: |
| Procession | 5,209 | 1,072,052 | 2,019,040 | 202,218 | 406,916 |
| Skyline | 4,905 | 998,388 | 2,019,040 | 275,268 | 284,990 |
| Canal | 5,219 | 1,073,660 | 2,019,040 | 206,214 | 368,234 |
| Bridge | 5,219 | 1,073,660 | 2,019,040 | 45,084 | 357,954 |
| Clock bench | 5,219 | 1,073,660 | 2,019,040 | 192,880 | 399,040 |
| Home | 5,219 | 1,073,660 | 2,019,040 | 70,384 | 383,130 |
| Gate works | 4,905 | 998,388 | 2,019,040 | 70,958 | 356,350 |
| Aqueduct | 4,976 | 1,014,848 | 2,019,040 | 194,980 | 309,640 |

The home is a useful shadow test. Only 70,384 camera triangles remain in that view, while the light still selects 383,130 triangles across the district. The gallery and workshop doors stay open, so a future culling test should check the shadows visible through them.


### Reproduce

```sh
cargo test --locked -p maybraid-world-playground -p urbanization-developments -p building-shaders --lib --example quarters
cargo test --locked -p urbanization-developments --lib orra_corpus -- --ignored --nocapture
export MAYBRAID_QUARTER_AUDIT=1 MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56
export MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy
cargo run --locked -p maybraid-world-playground --example quarters -- /tmp/orra73 73 races orra orra-works gutter orra-crown orra-bridge orra-gallery orra-clockmaker orra-home orra-court orra-high orra-bearing well dial veins steps kilns court orra-cross orra-branch orra-map
cargo run --locked -p maybraid-world-playground --example quarters -- /tmp/orra-detail 73 orra-wheel orra-climb orra-rest orra-shop
cargo run --locked -p maybraid-world-playground --example quarters -- /tmp/orra114 114 races orra orra-map orra-bridge gutter
```
