# Loom Gate and Palm Court

## Loom Gate

[Inside Loom Gate](../loom-gate/README.md) follows the completed floors through the weaving house, garden apartment, studio and both gate pylons.

[The pedestrian version of Palm Court in #1751](../final/README.md#palm-court) has a second life as Loom Gate. Its twenty building sites, unequal towers, two rows of palms and furnished rooms remain in place. The walk leads to a dye bath and an open passage under a suspended shuttle. Look for a miniature of the gate on the architect’s table.

| Pedestrian court in #1751 | Loom Gate |
| --- | --- |
| [![Walk under the streamers](../final/frames/avenue.webp)](../final/frames/avenue.webp) | [![Embroidered runners](loom-avenue.webp)](loom-avenue.webp) |
| [![Cleft between the towers](../final/frames/pool.webp)](../final/frames/pool.webp) | [![Suspended shuttle above the passage](loom-pool.webp)](loom-pool.webp) |
| [![Earthen screen](../final/frames/fins.webp)](../final/frames/fins.webp) | [![Apartment gallery and tall windows](loom-fins.webp)](loom-fins.webp) |
| [![Original skyline](../final/frames/city.webp)](../final/frames/city.webp) | [![View across the quarter](loom-city.webp)](loom-city.webp) |

| On the walk | In the studio |
| --- | --- |
| [![Walk to the dye bath](loom-walk.webp)](loom-walk.webp) | [![The gate in miniature](loom-office.webp)](loom-office.webp) |

To capture the new quarter, use the command below with the camera names `loom-avenue loom-pool loom-fins loom-city loom-walk loom-eye loom-roofs loom-skyline loom-office loom-apartment`. These names keep both sets of frames separate.

## Palm Court · Deeper folds

[The red and ochre canopies](https://github.com/ramate-io/maybraid/commit/911e8eec7ba0d08307ccbd1051ba3b4899d95484) drop another 2.29 metres at the centre, with their four corners fixed. The two blue sails by the rain collector stay taut. The embroidery follows each fold in fabric coordinates.

| [Previous tension](https://github.com/ramate-io/maybraid/commit/d82ee8bbf4b6941a9d13450c24f78470592616e0) | Deeper folds |
| --- | --- |
| [![Taut canopies](avenue-sails.webp)](avenue-sails.webp) | [![Deeply draped canopies](avenue-drape.webp)](avenue-drape.webp) |
| [![Four taut sails](city-sails.webp)](city-sails.webp) | [![Two levels of tension](city-drape.webp)](city-drape.webp) |

## Palm Court · Sails over the water clock

From the avenue, two dyed sails frame the walk to the clock. A second pair reaches from the side towers to the rain collector. Each sail pulls up at two opposite corners and dips between its anchors. The stitching follows the folds. The gold hems repeat the edges of the garments at the scale of the street.

| [Watercolor study](https://github.com/ramate-io/maybraid/commit/a5664dd0a21665b4cd751d7c64e9a6e83bc61bc9) | Sails |
| --- | --- |
| [![Avenue with ringed balconies](avenue-watercolor.webp)](avenue-watercolor.webp) | [![Sails framing the clock](avenue-sails.webp)](avenue-sails.webp) |
| [![Corner shades on the gallery](fins-watercolor.webp)](fins-watercolor.webp) | [![Deep, rounded window openings above the planted gallery](fins-sails.webp)](fins-sails.webp) |
| [![Collector and stepped towers](city-watercolor.webp)](city-watercolor.webp) | [![Open crowns above the two pairs of sails](city-sails.webp)](city-sails.webp) |
| [![Stone pivots and bronze needle](pool-watercolor.webp)](pool-watercolor.webp) | [![Clock backed by tall ribs and teal sails](pool-sails.webp)](pool-sails.webp) |

One garden gallery remains outside each furnished suite. Above it, thick walls group several floors inside a single opening. The mesh forms the deep bevels and the shader rounds the edges of individual panes. The fins rise to different heights around the two towers. Smaller versions join the collector’s base to its woven bowl.

The sails are static. The field and hem share a tessellation and carry cloth coordinates in vertex colours. This keeps the pattern attached without a cloth simulation or another texture. The street, clock and fitted rooms keep the dimensions of the previous pass.

## The first two passes

The [material pass](https://github.com/ramate-io/maybraid/commit/4cb71216d03f15a218fc4cf2f61b77ffb4045c2a) restores the planted boulevard and gives the glass, metal, concrete and water different responses to light. The second pass keeps its street plan and cameras. It takes two ideas from the character designs, Meridian’s layered collar and the folded, metal-edged scales on Thorn’s armour.

| Material pass | Watercolor study |
| --- | --- |
| [![Stepped pool](pool-material.webp)](pool-material.webp) | [![Water clock on stone pivots](pool-watercolor.webp)](pool-watercolor.webp) |
| [![Boulevard and planted median](avenue-material.webp)](avenue-material.webp) | [![Mineral tracks and sheltered benches](avenue-watercolor.webp)](avenue-watercolor.webp) |
| [![Glass screens and planted balconies](fins-material.webp)](fins-material.webp) | [![Folded shades grouped around the gallery](fins-watercolor.webp)](fins-watercolor.webp) |
| [![Rain collector from above](city-material.webp)](city-material.webp) | [![Three collection galleries and the inlaid court](city-watercolor.webp)](city-watercolor.webp) |

### Reading the watercolor study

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
