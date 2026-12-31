# Palm Court · The water clock

The [material pass](https://github.com/ramate-io/maybraid/commit/4cb71216d03f15a218fc4cf2f61b77ffb4045c2a) restores the planted boulevard and gives the glass, metal, concrete and water different responses to light. The second pass keeps its street plan and cameras. It takes two ideas from the character designs, Meridian’s layered collar and the folded, metal-edged scales on Thorn’s armour.

| Material pass | Watercolor study |
| --- | --- |
| [![Stepped pool](pool-material.webp)](pool-material.webp) | [![Water clock on stone pivots](pool-watercolor.webp)](pool-watercolor.webp) |
| [![Boulevard and planted median](avenue-material.webp)](avenue-material.webp) | [![Mineral tracks and sheltered benches](avenue-watercolor.webp)](avenue-watercolor.webp) |
| [![Glass screens and planted balconies](fins-material.webp)](fins-material.webp) | [![Folded shades grouped around the gallery](fins-watercolor.webp)](fins-watercolor.webp) |
| [![Rain collector from above](city-material.webp)](city-material.webp) | [![Three collection galleries and the inlaid court](city-watercolor.webp)](city-watercolor.webp) |

## Reading the changes

The clock is a static architectural model. Its weighted needle sits over a channel that feeds the upper bowl. The guideways bend around the pool, where large street slabs give way to smaller radial courses. Bronze edges repeat at three scales, around the collector, below the gallery shades and along the handrails.

The shader uses local coordinates for the pigment wash and paving. The ground skips relief tracing. Window depth and skyline reflections remain approximations from the material pass. The shared 512 × 512 two-channel texture is baked once on placement.

## Reproduce the views

From the repository root, run the following command at each commit with a different output folder. The captures use seed 73 at 1280 × 800. The second pass also adds the street views `porch` and `rill`.

```sh
MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low \
MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_SKY_PHASE=0.56 \
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/palm-court 73 avenue boulevard city pool fins loom veranda office apartment atelier
```
