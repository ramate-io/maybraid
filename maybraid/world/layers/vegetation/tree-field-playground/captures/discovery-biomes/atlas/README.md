# Discovery biome survey

[Open the interactive gallery](index.html) · [Camera positions and vegetation layers](cameras.csv) · [Previous survey](../landscapes/README.md)

[Storybook](#storybook) · [Storybook skyline](#storybook-skyline) · [West Maui](#west-maui) · [Lush Jungle](#lush-jungle) · [Seceda](#seceda) · [Kumulipo](#kumulipo) · [Fruit Plains](#fruit-plains) · [Ag Town](#ag-town) · [Western Bay](#western-bay)

Open any image at its original size. For the swipe comparison, open `index.html` locally with this directory and its sibling `landscapes` kept together.

## Storybook

A lilac crown and a cream one frame the hollow. From above the ridge, copper, turquoise, violet and pink trees stand out even in the distance. The exposed banks show where the old crack pattern broke up.

![Storybook · Lilac and cream](lanterns.png)

| Across the hollow | Above the ridge |
| --- | --- |
| ![Storybook · Across the hollow](storybook.png) | ![Storybook · Above the ridge](festival.png) |

[Earlier crack pattern](earlier-cracks.png) · [Current hollow](storybook.png) · Drag the divider on **Across the hollow** in the interactive gallery to compare the banks at the same angle.

## Storybook skyline

The camera is in Open Tropics, looking east towards the Storybook survey point 1.44 km away. Look along the skyline for the change from green broadleaf trees to forked crowns with rose, violet, gold, copper, blue and cyan accents. [Drag the divider to compare](index.html#storybook-skyline).

| Shared broadleaf | Storytellers |
| --- | --- |
| ![Valley before](story-far-before.png) | ![Valley after](story-far.png) |
| ![Ridge before](story-low-before.png) | ![Ridge after](story-low.png) |

From roughly 900 to 1,060 m, the distant trees grow into view as nearby tree models retire. The game samples height and density from a 3 × 3 neighbourhood of terrain cells. Each tree uses one of eight silhouettes. For example, Trade Winds and Tropical Thicket share the jungle shape. Storytellers used to share the broadleaf shape with Rolling Oaks. The new colour choice stays fixed at each tree’s position as the camera moves.

## West Maui

Violet and coral grass runs down to a stream between mint-green crowns. From above, patches of rust and rose carry that colour across the open valley.

| Braid grass | Hillside |
| --- | --- |
| ![West Maui · Braid grass](coral.png) | ![West Maui · Hillside](maui.png) |

## Lush Jungle

Tall grass stands in a band of sunlight below the leaning trunks. At 158 m the camera is still among branches. The lower canopy view shows the blunt ends of some large limbs.

![Lush Jungle · Understory](undergrowth.png)

| High canopy | Lower canopy |
| --- | --- |
| ![Lush Jungle · High canopy](jungle.png) | ![Lush Jungle · Lower canopy](crowns.png) |

## Seceda

At 1,056 m, gold grass crosses the slope below a stand of dark conifers. The camera above the tree line shows the limit of the grass change. Blades give way to flat colour across the far side of the valley.

![Seceda · High ground](highland.png)

| Mountain slope | Tree line |
| --- | --- |
| ![Seceda · Mountain slope](alpine-ridge.png) | ![Seceda · Tree line](treeline.png) |

## Kumulipo

The upper fronds now rise from the centre, while the older fronds spread and bend down around the trunk. Drag the divider across the same Kumulipo palms from above and below. [Open the palm comparison](index.html#kumulipo).

| Previous crowns | Fuller crowns |
| --- | --- |
| ![Canopy before](palms.png) | ![Canopy after](palms-full.png) |
| ![From below before](island.png) | ![From below after](island-full.png) |

![Across the canopy](pair.png)

![Overhead](overhead.png)

The two matched cameras use the same noon lighting and world seed. The close, medium and far frond templates still submit 144, 76 and 40 triangles per selected frond. Crown width can affect visibility, detail selection and pixel coverage. These software-rendered frames are for visual review. Measure performance on the target GPU.

## Fruit Plains

Pink and white blossoms alternate with green crowns. The fruit trees follow planted rows, while the peach and violet grass grows across the aisles.

![Fruit Plains · Orchard in bloom](bloom.png)

## Ag Town

Small, regularly spaced vines are easiest to see from the lower camera. The palms, wild grass and drifts of pink make the vineyard hard to pick out from above.

| Between the vines | Field edge |
| --- | --- |
| ![Ag Town · Between the vines](vines.png) | ![Ag Town · Field edge](vine-hill.png) |

## Western Bay

Look past the pale boulder towards the two bare trunks, then along the shoreline in the second view. Tall clumps keep one upright card as they thin from 134 to 200 m. Short grass still ends at 134 m. [Compare the two distances](index.html#western-bay).

| Previous range | Extended tall grass |
| --- | --- |
| ![Previous Bay slope](bay-slope.png) | ![Western Bay · Bay slope](bay-slope-tall.png) |
| ![Previous Strand](strand.png) | ![Western Bay · Strand](strand-tall.png) |

At the slope camera, the passive grass audit recorded the following counts on render frame 60. The last column uses 16 triangles per near blade, eight per middle blade and two per distant card. Both draws fit the existing buffers. These counts exclude shading cost and do not predict frame time.

| Range | Candidate sites | Near | Middle | Cards | Grass triangles |
| --- | ---: | ---: | ---: | ---: | ---: |
| 134 m | 20,736 | 7,618 | 4,120 | 8,210 | 171,268 |
| Up to 200 m | 20,736 | 7,618 | 4,120 | 8,158 | 171,164 |

The first readback at the starting position showed a small increase from 7,666 to 7,831 cards. Near and middle counts held at 12,980 and 3,471. Overall grass geometry changed by +0.13% there and −0.06% on the slope. Neither sample overflowed. Reproduce the counts with `MAYBRAID_GRASS_AUDIT=draw` and `RUST_LOG=warn,vegetation_grass_field=info`, allowing the camera to settle between readbacks.

[Earlier slope](../landscapes/bay-slope.png) · [Earlier strand](../landscapes/strand.png)

## How to revisit the sites

These are direct 1024 × 576 captures in Discovery, at noon, from fresh saves with the default world seed of 42. They use software Vulkan, low shadows and proxy canopy shadows. A local capture launcher delayed drawing while terrain streamed and increased loading budgets. It left biome selection and plant placement to the game.

The jungle and orchard frames were captured before the final change to the bare-ground crack mask. The earlier Storybook frame shows the same camera before that change. Wind and terrain streaming can differ slightly between runs.

Two sites produced urban generation errors in this debug build. Building panels failed to triangulate at Ag Town, and some parcels at West Maui were too small for the development inset. The game left those requests partially complete. Buildings may be missing at both sites.

The [camera table](cameras.csv) records the forest recipe at each camera’s X and Z. Blending and the view across nearby cells can bring other plants into the frame. The table also lists camera position in metres, angles in radians and terrain mesh counts from screenshot request through readback. The final column counts frames during that interval with terrain meshes still loading. A nonzero count can include tiles outside the view.

Start the game with `--start-at=X,Z`. Use `sky noon`, `sky pause` and `mode free`, then `diagnostics camera X Y Z YAW PITCH` with the corresponding row.
