# Discovery in the game world

**[Regional survey](atlas/README.md)** · [Interactive gallery](atlas/index.html) · [Landscape comparisons](landscapes/README.md) · [Broad desert ridges and crags](landscapes/README.md#owls-desert)

Compare the [distant Storybook forest](atlas/README.md#storybook-skyline), [palm crowns in Kumulipo](atlas/README.md#kumulipo) and [tall grass at Western Bay](atlas/README.md#western-bay). The regional survey also covers jungle, mountain, tropical and agricultural sites. The original survey and first pass are preserved below.

[Survey comparisons](#survey-comparisons) · [Closer views](#closer-views) · [Dunes](#dunes) · [Large rocks and dunes](formations/README.md) · [Camera positions](cameras.csv) · [Isolated stands](stands.md)

## Survey comparisons

[Mi Robles](#mi-robles--headland) · [Riparian](#riparian--strand) · [Taiga](#taiga--mountain-pass) · [Kumulipo](#kumulipo--eastern-island) · [Lush Jungle](#lush-jungle--valley) · [Fruit Plains](#fruit-plains--southern-ridge) · [Owl’s Desert](#owls-desert--uplands)

The left column shows the original Discovery survey at `a209e20`. The right column shows the updated game at the same camera position, yaw and pitch. Open any image for the full 1024 × 576 capture. Biome names refer to the cell under the camera. Nearby cells can contribute trees, shrubs and grass.

### Mi Robles · headland

The white slabs and tall conifer in the foreground line up in both views. Short trees and saplings now cover much of the open headland, with gaps between the groups.

| Original survey | Updated Discovery |
| --- | --- |
| ![Mi Robles · headland before](survey/headland.png) | ![Mi Robles · headland after](world/headland.png) |

### Mi Robles · oak grove

Use the pale rock on the left and the forked oak in the middle as landmarks. The new saplings and grass fill the gap between them.

| Original survey | Updated Discovery |
| --- | --- |
| ![Mi Robles · oak grove before](survey/oaks.png) | ![Mi Robles · oak grove after](world/oaks.png) |

### Riparian · strand

Use the purple rocks at the right to line up the slope. A group of broadleaf trees now occupies the hillside where thin conifers stood in the survey.

| Original survey | Updated Discovery |
| --- | --- |
| ![Riparian · strand before](survey/strand.png) | ![Riparian · strand after](world/strand.png) |

### Riparian · western bay

The two massive trunks on the left are gone from this view. Trees cluster along the near shore, with more open ground between them.

| Original survey | Updated Discovery |
| --- | --- |
| ![Riparian · western bay before](survey/west-bay.png) | ![Riparian · western bay after](world/west-bay.png) |

### Taiga · mountain pass

The view past the cliff is more open. Narrow conifers stand out against the rock, and the broad crowns across the pass are absent in this frame.

| Original survey | Updated Discovery |
| --- | --- |
| ![Taiga · mountain pass before](survey/taiga.png) | ![Taiga · mountain pass after](world/taiga.png) |

### Kumulipo · eastern island

This hillside changes less than Mi Robles. Follow the palms and clumps of blue-green foliage above the orange boulders. The distant bank differs between the two frames.

| Original survey | Updated Discovery |
| --- | --- |
| ![Kumulipo · eastern island before](survey/east-island.png) | ![Kumulipo · eastern island after](world/east-island.png) |

### Lush Jungle · valley

The original camera sat inside a crown. From the same position the valley is now visible, which makes distant tree density hard to compare.

| Original survey | Updated Discovery |
| --- | --- |
| ![Lush Jungle · valley before](survey/jungle.png) | ![Lush Jungle · valley after](world/jungle.png) |

### Fruit Plains · southern ridge

Flowering grass fills the opening in front of the cliff. The white orchard crowns at the left of the survey are gone from this angle.

| Original survey | Updated Discovery |
| --- | --- |
| ![Fruit Plains · southern ridge before](survey/orchard.png) | ![Fruit Plains · southern ridge after](world/orchard.png) |

### Owl’s Desert · uplands

Look for fine ripples near the camera and longer crescent ridges between the trees. The four additional desert views below show how the sand meets the rocks.

| Original survey | Updated Discovery |
| --- | --- |
| ![Owl’s Desert · uplands before](survey/desert.png) | ![Owl’s Desert · uplands after](world/desert.png) |

## Closer views

These additional views use the same streamed game world. The free camera moves down toward player height or turns across the slope.

| Mi Robles · under the oaks | Mi Robles · looking downslope |
| --- | --- |
| ![Mi Robles · under the oaks](world/oaks-grass.png) | ![Mi Robles · looking downslope](world/oaks-slope.png) |

| Taiga · at grass height | Taiga · across the slope |
| --- | --- |
| ![Taiga · at grass height](world/taiga-meadow.png) | ![Taiga · across the slope](world/taiga-slope.png) |

| Lush Jungle · in the grass | Riparian · near the shore |
| --- | --- |
| ![Lush Jungle · in the grass](world/jungle-grass.png) | ![Riparian · near the shore](world/bay-grass.png) |

| Fruit Plains · across the valley | Riparian · overlooking the bay |
| --- | --- |
| ![Fruit Plains · across the valley](world/orchard-valley.png) | ![Riparian · overlooking the bay](world/bay-slope.png) |

## Dunes

[See the largest ridges, crescents and rock formations measured around this site.](formations/README.md)

These four in-game views show Owl’s Desert at X 102400 m, Z 68800 m. Look for the ripples across the flats and the curved ridges between the rocks.

| Across the ridges | Among the rocks |
| --- | --- |
| ![View across the dune field](dunes-ridges.png) | ![Dunes winding between boulders](dunes-rocks.png) |
| **High view** | **Low view** |
| ![Crescents seen from above](dunes-high.png) | ![Wind ripples and the lee slope](dunes-low.png) |

## Capture notes

Discovery rendered these PNGs directly at noon, starting with a fresh save for each site. Both sets use 1024 × 576, software Vulkan, low shadows and proxy canopy shadows. The survey used Sharp. The new runs let the game select the preset automatically and recorded a 1024 × 576 render target.

For runs with mesh counts in the camera table, a temporary launcher delayed drawing while terrain streamed in and adjusted loading budgets. The table records the lowest mesh count and the highest terrain entity count from the frame before each screenshot request through readback. Matching counts mean every tracked terrain entity had a mesh throughout that interval. Blank counts indicate a regular game run without the counter. Vegetation and water can still load separately. The distant waterline differs in some views.

The settlement generator reported errors at Lush Jungle and Fruit Plains. Some buildings may be missing at those two sites.

[Camera positions and capture frames](cameras.csv) use metres for X, Y and Z and radians for yaw and pitch. For a repeat visit, start Discovery at the listed X and Z, switch to free camera, then use `diagnostics camera X Y Z YAW PITCH` with agent diagnostics enabled.
