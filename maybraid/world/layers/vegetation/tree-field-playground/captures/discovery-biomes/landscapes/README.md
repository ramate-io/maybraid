# Discovery landscapes

[New regional survey](../atlas/README.md) · [First pass and original survey](../README.md) · [Camera positions and frames](cameras.csv)

Each pair uses the same in-game camera, frozen at noon. Open either image for the full 1024 × 576 frame.

## Western bay

Look across the grass toward the tree line. The upright clumps now carry across the middle distance, and the grass thins over seams of stone.

| First pass | Revised |
| --- | --- |
| ![The strand before](../world/strand.png) | ![The strand after](strand.png) |
| ![Western bay at grass height before](../world/bay-grass.png) | ![Western bay at grass height after](bay-grass.png) |
| ![The slope behind the strand before](../world/bay-slope.png) | ![The slope behind the strand after](bay-slope.png) |
| ![The whole bay before](../world/west-bay.png) | ![The whole bay after](west-bay.png) |

## Mi Robles

The pale slabs on the left mark the same spot in both grove views. The wider oaks grow in groups of mixed ages. Smaller trees cluster around some mature trunks, leaving openings between stands.

| First pass | Revised |
| --- | --- |
| ![Oak grove before](../world/oaks.png) | ![Oak grove after](oaks.png) |
| ![The headland above the sea before](../world/headland.png) | ![The headland above the sea after](headland.png) |
| ![The grove at walking height before](../world/oaks-grass.png) | ![The grove at walking height after](oaks-grass.png) |
| ![Looking across the hillside before](../world/oaks-slope.png) | ![Looking across the hillside after](oaks-slope.png) |

## Taiga

The spruce sprays widen toward the lower branches. Cool foliage and darker ground separate this pass from the warmer oak country.

| First pass | Revised |
| --- | --- |
| ![Mountain pass before](../world/taiga.png) | ![Mountain pass after](taiga.png) |
| ![The mountain slope before](../world/taiga-slope.png) | ![The mountain slope after](taiga-slope.png) |
| ![The mountain meadow before](../world/taiga-meadow.png) | ![The mountain meadow after](taiga-meadow.png) |

## Owl’s Desert

Start with the original viewpoint, then follow the ridges beyond it. The close relief and the large crests use the same sand material.

| First pass | Revised |
| --- | --- |
| ![The lone tree in the desert before](../world/desert.png) | ![The lone tree in the desert after](desert.png) |

### Beyond the survey camera

![A double crest between trees and a crag line](crest.png)

The nearer ridge spans **158.8 m** with **12.1 m** of relief. Its long, shallow approach and steeper lee face use a shared mesh for rendering and collision.

![Broad dune seen from above](great-ridge.png)

A second ridge spans **170.3 m** with **13.8 m** of relief. Span is the tip-to-tip projection along the ridge. Relief is the highest crest vertex above its sampled bed, excluding the slope of the surrounding land.

![Looking along the second ridge](lee.png)

![The long crag line](crag-line.png)

This formation has 17 blocks. The first and last centers are **80 m** apart in plan view. Sand buries parts of the line, especially on the right.

## Capture notes

Discovery rendered these images directly from fresh saves using software Vulkan, low shadows and proxy canopy shadows. A temporary launcher held drawing during initial streaming, increased loading budgets and logged terrain mesh counts. The camera table records world coordinates in metres, angles in radians, and the request and readback frames. The desert views precede the final forest density and conifer adjustments. The bay views precede the last change to the pattern of the spruce needles.

Grass clumps fade out by 134 m, up from 90 m. Individual plants can drop out sooner when they become too small on screen.
