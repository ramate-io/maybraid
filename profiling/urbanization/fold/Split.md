# The Fold · Split field

[![The Fold from above the south end of the launch trench](split/fold-dawn.webp)](split/fold-dawn.webp)

From the trench, each pair of blades looks like an eye. Walk forward and the eye opens. The tips pass each other several metres apart, one on either side of the crossing. Two pairs carry streets between the banks. The other two leave the sky open.

[Same cameras](#same-cameras) · [Two seeds](#two-seeds) · [Routes](#routes) · [Rendering cost](#rendering-cost) · [Earlier study](README.md)

## Same cameras

Seed 73, the same valley, sky phase and shadow settings. Select a frame to see it at full size.

| Previous Fold | Split field |
| --- | --- |
| [![Ring arches over the rail](rail.webp)](rail.webp) | [![Offset field blades from the rail](split/rail.webp)](split/rail.webp) |
| [![Round apartment stacks and tall freight backs](fold.webp)](fold.webp) | [![Hollow crowns, flared homes and freight forks](split/fold.webp)](split/fold.webp) |
| [![Continuous round sills](terrace.webp)](terrace.webp) | [![Folded aprons and shaded openings](split/terrace.webp)](split/terrace.webp) |
| [![The old bridge between hangers](fold-crossing.webp)](fold-crossing.webp) | [![The walk between blades](split/fold-crossing.webp)](split/fold-crossing.webp) |
| [![The gallery under beam ends](fold-gallery.webp)](fold-gallery.webp) | [![The gallery under curved supports](split/fold-gallery.webp)](split/fold-gallery.webp) |
| [![Original view from the shared table](loft.webp)](loft.webp) | [![View through the new sill](split/loft.webp)](split/loft.webp) |
| [![Across the old arch](lifts.webp)](lifts.webp) | [![Across the new field](split/lifts.webp)](split/lifts.webp) |
| [![Original plan](fold-plan.webp)](fold-plan.webp) | [![New plan](split/fold-plan.webp)](split/fold-plan.webp) |

The homes push out furthest about two thirds of the way up. Each floor folds up at its shoulders and dips at the centre, keeping the view open from the table. The upper floors draw back toward a hollow crown. The window cloth, planters and bronze sill stay with the building when the furniture unloads.

| From below | From above the gallery |
| --- | --- |
| [![Sculpted undersides facing the trench](split/fold-bank.webp)](split/fold-bank.webp) | [![The winch drums and open forks](split/fold-winch.webp)](split/fold-winch.webp) |

Behind the homes, the freight walls stop at the drums. A pair of open forks carries the lines above each workshop. Their heights change along the bank. The hoists are stationary.

## Two seeds

Seed 73 has a low gallery, four storeys above the street. Seed 114 raises it by two storeys and halves the distance between bridges. Which blade reaches higher changes independently at each pair.

| [Seed 73](plan-73.png) · 16.4 m gallery · 52 m between bridges | [Seed 114](plan-114.png) · 24.6 m gallery · 26 m between bridges |
| --- | --- |
| [![Seed 73 approach](split/fold-dawn.webp)](split/fold-dawn.webp) | [![Seed 114 approach](split/114-fold-dawn.webp)](split/114-fold-dawn.webp) |
| [![Seed 73 at rail height](split/rail.webp)](split/rail.webp) | [![Seed 114 at rail height](split/114-rail.webp)](split/114-rail.webp) |
| [![Seed 73 from the bridge](split/fold-crossing.webp)](split/fold-crossing.webp) | [![Seed 114 from the bridge](split/114-fold-crossing.webp)](split/114-fold-crossing.webp) |
| [![Seed 73 upper levels](split/fold-rim.webp)](split/fold-rim.webp) | [![Seed 114 upper levels](split/114-fold-rim.webp)](split/114-fold-rim.webp) |

## Routes

The [new survey](split/Survey.csv) matches the [previous survey](Survey.csv) on floor counts, crossings, deck heights and side doors for every seed from 0 through 511. Ten residential towers and eighteen freight halls give 105–130 occupied floors per seed. There are 374 combinations of bridge positions, gallery height and freight links. The street grid and tower positions stay fixed.

The [route checks](../../../maybraid/world/layers/urbanization/developments/src/quarters/fold/checks.rs) sample a 70 cm wide, 1.8 m tall walker through the furnished geometry. Across 60,617 floors they check routes from the trench, up the stairs, across both galleries and bridges, and through the homes and workshops. Separate checks keep the blades clear of the widest terraces at both mesh resolutions and reserve 10 m across the launch line up to 16 m above the trench datum. Player movement and ship physics remain untested.

[![Looking through the field at flight height](split/fold-throat.webp)](split/fold-throat.webp)

## Rendering cost

The [16 profiles](../../../maybraid/world/layers/urbanization/developments/src/quarters/fold/profile.rs) share two mesh resolutions per shape across all towers. The lower resolution uses half the sections. The 20-byte plan still addresses rooms with two bytes apiece. Up to eight nearby floors are furnished at once.

| Logical footprint | Previous | Split field |
| --- | ---: | ---: |
| Exterior instances, seed 73 | 3,877 | 4,107 |
| All rooms expanded, seed 73 | 10,276 | 10,506 |
| Exterior plus eight largest rooms, seed 73 | 4,459 | 4,689 |
| Largest bounded instance count, 512 seeds | 4,955 | 5,217 |
| Largest logical payload including lamps, bytes | 238,224 | 250,800 |

The [previous](Buffers.csv) and [new](split/Buffers.csv) GPU counts below use the same first five camera stops in software Vulkan. Page and template buffers are separate from the logical footprint. The template cache grows as new rooms appear. Shadow counts cover selected triangles before cascade draws. Terrain, trees and other scene resources are excluded. These measurements cannot predict frame rate on player hardware.

At the rail, the new design adds 2% to camera triangles and 2.5% to shadow triangles. Its page grows by 122 KB and its template cache by 232 KB. Indirect command slots per pass rise from 273 to 370, with 114 active camera batches up from 83. The close terrace view adds 13.5% to camera triangles, while the distant skyline uses 3.8% fewer. A useful next cost check would be to measure the fine bronze seams and inner ribs separately at distance.

| Seed 73 | Page bytes | Template bytes | Camera triangles | Shadow triangles |
| --- | ---: | ---: | ---: | ---: |
| Terraces | 862,764 → 959,172 | 774,464 → 1,006,792 | 156,040 → 177,052 | 416,776 → 449,976 |
| Trench | 831,256 → 953,068 | 774,464 → 1,006,792 | 350,524 → 357,408 | 397,712 → 407,724 |
| Shared table | 855,568 → 951,976 | 774,464 → 1,006,792 | 190,256 → 206,740 | 452,912 → 469,316 |
| Skyline | 745,572 → 841,980 | 774,464 → 1,006,792 | 338,088 → 325,200 | 338,320 → 325,432 |
| Gallery | 857,580 → 953,988 | 917,976 → 1,150,304 | 201,368 → 219,212 | 443,276 → 450,796 |

### Reproduce

From the repository root, run the regular tests and the extended route survey. The last two commands produce the views and log the buffer counts.

```sh
cargo test --locked -p maybraid-world-playground -p urbanization-developments -p building-shaders --lib --example quarters
cargo test --locked -p urbanization-developments --lib fold_corpus -- --ignored --nocapture
export MAYBRAID_QUARTER_AUDIT=1 MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56
export MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy
cargo run --locked -p maybraid-world-playground --example quarters -- /tmp/split73 73 terrace rail loft fold fold-gallery fold-crossing lifts fold-plan fold-dawn fold-throat fold-bank fold-rim fold-winch
cargo run --locked -p maybraid-world-playground --example quarters -- /tmp/split114 114 fold-dawn fold-crossing rail fold-rim
```
