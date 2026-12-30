# Architecture on the Discovery river bend

These are alternative builds on the same stretch of valley in [#1742](https://github.com/ramate-io/maybraid/pull/1742), seed 73. Each image comes from the game camera. The world streams the terrain, water, sky and surrounding forest. The study places one quarter at a time and clears it before placing the next one.

## Meridian and Eclipse

A pilot crossing the river sees an illuminated ring. At Meridian it frames the flight path. The little rings on the decks below mark berths. At Eclipse the same geometry has a different purpose. The berths have become planted shrines, and three inclined rings enclose a black sun.

| [Meridian landing field](port.png) | [Eclipse precinct](eclipse.png) |
| --- | --- |
| ![Bridge network and berths](port.png) | ![Shrines and orbital relic](eclipse.png) |

[Crossing the main span](span.png) · [Skiff on approach](flight.png) · [The black sun](relic.png)

The two sites share a radial layout. Each outer platform gets an angle and a distance. The generator joins its inner rim to the hub with a bridge, placing the parapets, lights, ribs and abutments in that span's local frame. The dock, planted court and spire can change independently of the span.

## Saffron Exchange

| [Walled market town](town.png) | [Trade street](lane.png) |
| --- | --- |
| ![Watchtowers and roof bridges](town.png) | ![Shopfronts and sails](lane.png) |

[Inside the covered bazaar](bazaar.png) · [Earlier blockout from the same angle](earlier-town.png)

The long market vault is the address. Towers replace selected house lots, two gaps in the rows of stalls serve as cross passages, and stair houses carry rooftop crossings. Cloth, dye vessels and spice trays repeat at the scale of a person. The seed changes setbacks, house widths, roof heights and stock.

## Court of the Two Suns

| [The precinct](district.png) | [Inside the younger prayer hall](temple.png) |
| --- | --- |
| ![Stone terraces and later infill](district.png) | ![Sun altar, cushions and lamps](temple.png) |

[Processional avenue](approach.png)

The old observatory has a massive stone base and a weathered procession of lintels. Later houses occupy the edges. The smaller tiled prayer hall repeats the sun device above its altar.

## Palm Court

| [City skyline](city.png) | [The avenue](avenue.png) |
| --- | --- |
| ![Terraces and solar observatory](city.png) | ![Crossings and planted median](avenue.png) |
| [The architect's office](office.png) | [The apartment](apartment.png) |
| ![Model table and drafting wall](office.png) | ![Woven carpet and reading corner](apartment.png) |

The modern quarter puts two occupied first floors above the shop arcades. The stair openings, boards and bookcases share a grid. The apartment gets a living room, kitchen and sleeping alcove. The practice across the street gets workstations, a pinboard and a model of the skyline. Other upper storeys are exterior shells.

## Reproduction and limits

From the repository root, with a fresh Discovery save, run the following command. Append one or more image stems after the seed to restrict the camera list.

```sh
MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy \
  cargo run --locked -p maybraid-world-playground --example quarters -- /tmp/valley 73
```

The [launcher](../../../maybraid/world/playground/examples/quarters.rs) fixes the sky phase and requests 1280 × 800. It waits for published ground and checks a 33 × 33 grid across the main foundation for water. Footings extend downhill from a surveyed high point. The study reserves a common clearing for these overlapping alternatives through the Chico HCSG root. The trees within the walls are placed by the site procedures. Normal saves get no such clearing.

The [quarter procedures](../../../maybraid/world/layers/urbanization/developments/src/quarters.rs) use local metres. The large street axes and room programs are authored. The seed varies lots, repetitive bays, selected storeys, ornament and planting. The public pad planner also reserves the planted banks and approach stairs outside the main foundation for a terrain host. The review launcher leaves the streamed terrain in place. The steep valley walls and some trees perched on them are visible behind Palm Court.

The renderer shares meshes and materials across repeated instances. The GPU shades stone, tiling, wood and woven ornament. Each placed part still has a Bevy entity in this study. Production streaming, full building LOD, walk colliders, pathfinding, interactable furniture and flight behaviour remain separate work. The craft in these frames are static. These Linux software Vulkan captures are visual checks. They give no native GPU timing data.

## Variation and rendering cost

The first three numeric columns count the seed 73 descriptors. A mesh key includes the shape and its quantized geometric parameters. Bevy can reuse the same mesh and material for each occurrence of a pair. These counts describe the inputs to the renderer, before culling, shadows or batching.

| Procedure | Placed pieces | Mesh keys | Mesh and finish pairs | Piece range across seeds 0–63 |
| --- | ---: | ---: | ---: | ---: |
| Exchange | 9,018 | 77 | 228 | 8,305–9,189 |
| Court of the Two Suns | 8,102 | 89 | 211 | 8,100–8,199 |
| Palm Court | 10,076 | 66 | 164 | 9,495–10,932 |
| Meridian | 967 | 28 | 51 | 949–997 |
| Eclipse | 1,417 | 31 | 49 | 1,393–1,465 |

For each of the five procedures, the ordered sequence of part centers differed from seed 73 on all 64 seeds. This checks physical variation beyond recoloring. It does not measure the diversity of floor plans.
