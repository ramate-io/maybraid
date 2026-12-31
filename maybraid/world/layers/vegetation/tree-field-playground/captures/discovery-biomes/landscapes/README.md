# Discovery landscapes

[New regional survey](../atlas/README.md) · [First pass and original survey](../README.md) · [Camera positions and frames](cameras.csv)

Each pair uses the same in-game camera, frozen at noon. [View the archived comparisons](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/maybraid/world/layers/vegetation/tree-field-playground/captures/discovery-biomes/landscapes/README.md).

## Western bay

Look across the grass toward the tree line. The upright clumps now carry across the middle distance, and the grass thins over seams of stone.

## Mi Robles

The pale slabs on the left mark the same spot in both grove views. The wider oaks grow in groups of mixed ages. Smaller trees cluster around some mature trunks, leaving openings between stands.

## Taiga

The spruce sprays widen toward the lower branches. Cool foliage and darker ground separate this pass from the warmer oak country.

## Owl’s Desert

Start with the original viewpoint, then follow the ridges beyond it. The close relief and the large crests use the same sand material.

### Beyond the survey camera

The nearer ridge spans **158.8 m** with **12.1 m** of relief. Its long, shallow approach and steeper lee face use a shared mesh for rendering and collision.

A second ridge spans **170.3 m** with **13.8 m** of relief. Span is the tip-to-tip projection along the ridge. Relief is the highest crest vertex above its sampled bed, excluding the slope of the surrounding land.

The crag line has 17 blocks. The first and last centers are **80 m** apart in plan view. Sand buries parts of the line, especially on the right.

## Capture notes

Discovery rendered these images directly from fresh saves using software Vulkan, low shadows and proxy canopy shadows. A temporary launcher held drawing during initial streaming, increased loading budgets and logged terrain mesh counts. The camera table records world coordinates in metres, angles in radians, and the request and readback frames. The desert views precede the final forest density and conifer adjustments. The bay views precede the last change to the pattern of the spruce needles.

Grass clumps fade out by 134 m, up from 90 m. Individual plants can drop out sooner when they become too small on screen.
