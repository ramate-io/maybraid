# Crown scale in Discovery

Open [East](east.png) alongside the [previous East](../horizon/last-east.png).
The turquoise crown in the lower right used to lose its finer geometry because
its grove was far away. The two diagnostic images show the actual foliage
draw band in the color pass. Green denotes full detail, amber the middle
band and pink the coarsest. Ignore the background in these two early frames.
Terrain was still streaming.

| Earlier selection | Projected size |
| --- | --- |
| ![East before](bands-before.png) | ![East after](bands-after.png) |

For stationary, admitted trees, a ball or layered-ball record below 10 pixels
uses the coarsest template. It gets the middle template up to 36 pixels, then
full detail. Size means the largest authored axis projected at the clump
center using camera range, viewport height and vertical field of view.
The test stays independent of camera yaw. Grove residency, subpixel thinning,
the persistent anchor, moving tree handling and sun selection remain separate.

The broadleaf surface retains the lower attachment across all three templates.
The fringe keeps a prefix of the same sprays. Moving inward adds sprays and
arches their centers. The full template uses 384 of 432 available vertex
slots. The middle and coarsest use 156 of 228 and 120 of 120. A 3D field
breaks up the core and cuts into its edges. The shadow proxy covers the
smaller broadleaf outline. Skylight variation over the tree and cool shade
between distant stands carry some depth past the last shadow cascade.
They do not cast additional shadows on terrain.

## Repeat the views

Use the [Discovery replay instructions and scripts](../horizon/README.md#replay)
from the parent change. The original scripts use the same cameras, including
the compass sweep, Forest Crowns and the afternoon Edge. For two more views
backing away from Forest Crowns, use the following at noon.

```
diagnostics camera 1781 -310.5 985 3.12 -0.31
diagnostics camera 1780 -296 940 3.12 -0.31
```

Origin runs at 800 × 450 with Low shadows. Area 1746 runs at 960 × 540 with
High shadows. Both use GPU vegetation, Sharp and proxy canopy shadows.
The capture build ran on software Vulkan with an 80 ms scene spawn budget.
It suspended camera drawing during part of warmup and reloaded the vegetation
shaders in place. These are visual checks only. The two diagnostic frames
predate the final paint changes. Camera poses repeat across passes, while
wind, actors and streamed terrain can change.

## Remaining visual issues

The north mountain has less forest coverage than in the earlier review.
The same gaps persisted with the previous terrain shader loaded in this
session and after extra warmup. Matching aggregate tile counts do not
establish that the same tiles were drawn. Inspect the per-tile visibility
and actual draws before attributing this to the distance blend.
