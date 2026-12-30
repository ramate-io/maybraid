# Large rocks and dunes in Owl’s Desert

These measurements cover the first pass. [See the new ridges and longer crag lines](../landscapes/README.md#owls-desert) for the expanded range.

[Back to Discovery](../README.md) · [Dunes](#dunes) · [Rock formations](#rock-formations) · [Measurements](#measurements) · [Camera poses](cameras.csv)

These are in-world Discovery screenshots from around the [original desert viewpoint](../world/desert.png). I surveyed the 81 terrain detail patches around X 102400 m, Z 68800 m on seed 42. That 864 m square contained 49 ridges, 152 crescents and 29 inland outcrops. These are the largest examples I found there.

## Dunes

| Longest ridge · 91.7 m span, 3.1 m rise | Widest crescent · 55.6 m span, 2.7 m rise |
| --- | --- |
| ![A long winding ridge around a rock group](longest.png) | ![A low crescent below a tree](crescent.png) |

The tallest ridge in the survey spans **91.4 m** and rises **5.4 m** above its bed. The two views below show the same crest from opposite sides.

| From above | Looking along the slope |
| --- | --- |
| ![Windward slope and two bends of the crest](ridge.png) | ![Low view of the same ridge](ridge-low.png) |

## Rock formations

| Tallest fins · 34.6 m span, 13.0 m rise | Largest tor · 17.7 m span, 10.7 m rise |
| --- | --- |
| ![Seven tilted fins with two high blades](fins.png) | ![Large rounded core with smaller satellite boulders](tor.png) |

| Longest crag · 51.1 m span, 6.5 m rise | Longest shelf · 41.1 m span, 4.7 m rise |
| --- | --- |
| ![An eleven-piece crag partly buried by a dune](crag.png) | ![A stepped stone ledge rising out of the sand](shelf.png) |

The sand covers part of the crag. [Look back from the opposite side](crag-side.png) to see how the rock line continues through the dune.

## Measurements

The [dune generator](../../../../../terrain/rock-field/src/dune.rs) gives winding ridges a 70–92 m span and crescents a 20–56 m span. Span measures the distance across the wind between the outermost mesh rows. The tips taper into the bed. Rise measures the highest crest vertex above the interpolated bed after the skirt offset. A ridge can add just under 5.9 m of relief. The sand uses a separate walkable mesh, so its relief adds to any slope beneath it.

Rock span measures the greatest horizontal distance between [profile vertices](../../../../../terrain/rock-field/src/profile.rs) above their respective blocks’ lowest sampled supports. Rise measures the highest vertex above its own block’s support. Sand or sloping ground can hide part of that shape.

I also ran the [inland formation recipes](../../../../../terrain/rock-field/src/formation.rs) on level, dry ground for 262,144 patch coordinates at seed 42, with both axes ranging from −256 through 255. The two maxima in each row can come from different formations. Larger examples may occur elsewhere.

| Recipe | Formations | Greatest span | Greatest rise |
| --- | ---: | ---: | ---: |
| Crag | 20,203 | 52.2 m | 10.6 m |
| Shelf | 22,539 | 46.3 m | 7.1 m |
| Fin | 25,376 | 38.0 m | 15.1 m |
| Tor | 15,728 | 20.9 m | 12.4 m |

The [lake shoreline](../../../../../terrain/durham/src/terrain/coast.rs) uses a separate 92 m section. A 52 m headland and 26 m offshore reef leave a 14 m crossing between them. Those lengths describe the terrain under the rock groups.

Discovery rendered the PNGs at noon at 1024 × 576. A temporary launcher recorded the live rock and dune data and adjusted loading budgets. The camera moved between formations while streaming continued, so distant scenery may vary. The [camera table](cameras.csv) lists metres for positions, radians for angles and the game frames at request and readback. The formation key contains the type and patch coordinates, plus a candidate number for dunes.
