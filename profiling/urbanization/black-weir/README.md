# Black Weir

[Compare GPU detail in Black Weir and three Loom Gate plans](GPU.md)

[Compare the generated districts](Seeds.md)

[Explore all twenty furnished towers](Walk.md) · [Loading distances and GPU proposal](LOD.md)

The images below show the [original exterior study](https://github.com/ramate-io/maybraid/commit/16662ef11c0ac4caa9c30d1ce6e2e13e16b9a73d). Use that revision for matching captures.

[![From the west quay, looking upstream toward the split towers](quay.webp)](quay.webp)

Black Weir takes the dark, uneven skyline of [the pedestrian court in #1751](../final/README.md#palm-court) to the water. The street splits into two quays. Five low bridges cross the channel, with three enclosed galleries high above them. At the far end, a narrow gap between two towers lets daylight through above the falls.

## Five matching views

Follow a row from left to right. Each image opens at full size.

| Palm Court in [#1751](https://github.com/ramate-io/maybraid/pull/1751) | [Loom Gate](../palm-court/README.md#loom-gate) | Black Weir |
| --- | --- | --- |
| [![Walk under the carpets](../final/frames/avenue.webp)](../final/frames/avenue.webp) | [![Walk to the shuttle](../palm-court/loom-avenue.webp)](../palm-court/loom-avenue.webp) | [![Upstream from the footbridge](avenue.webp)](avenue.webp) |
| [![Original roofs](../final/frames/skyline.webp)](../final/frames/skyline.webp) | [![Loom Gate roofs](loom-skyline.webp)](loom-skyline.webp) | [![Two banks of slate](skyline.webp)](skyline.webp) |
| [![Dark twin towers](../final/frames/pool.webp)](../final/frames/pool.webp) | [![Dye bath](../palm-court/loom-pool.webp)](../palm-court/loom-pool.webp) | [![Three drops between the towers](pool.webp)](pool.webp) |
| [![Original outer blocks](../final/frames/city.webp)](../final/frames/city.webp) | [![Pale outer blocks](../palm-court/loom-city.webp)](../palm-court/loom-city.webp) | [![Broken ridges](city.webp)](city.webp) |
| [![Red fins](../final/frames/fins.webp)](../final/frames/fins.webp) | [![Curved screens](../palm-court/loom-fins.webp)](../palm-court/loom-fins.webp) | [![Slate fins with copper edges](cut.webp)](cut.webp) |

## From the crossings

The broad screens lean out over recessed windows. Their sloping cuts recur at hand height in the lamps and the bronze leaves below the rails. Bands of rust and ochre cloth hang below each gallery.

| The upper footbridge | The gallery |
| --- | --- |
| [![A view into the cascade](basin.webp)](basin.webp) | [![Three lengths of cloth below the truss](span.webp)](span.webp) |

## Reproduce the views

Run from the repository root. The water and fabric are static. The quarter uses the same overhead map for contact shading and approximate reflections as Palm Court and Loom Gate.

```sh
MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low \
MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_SKY_PHASE=0.56 \
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/black-weir 73 weir-avenue weir-skyline weir-city weir-pool weir-quay \
  weir-race weir-cut weir-span weir-basin weir-downstream
```
