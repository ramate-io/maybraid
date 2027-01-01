# River valleys in Discovery

These free-camera views use the playable world. The wide shots are from `6974a919e`. The close view of the shallows is from `3d6a819df`, before the final change to the shading of distant crowns. The two earlier views document the intermediate pass before the final adjustments to the massive trees and bank deposits.

## Open woodland and massive trees

The camera is roughly 258 m above the river. Look for the individual trunks against the upper right hillside, the transition to smaller trees near the water and gaps between the deposits on the banks. A small blue patch on the far slope only appears in the revised view. Its cause is unconfirmed.

| [First look](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/first-look.png) | [Revised stand](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/delta.png) |
| --- | --- |
| [Crowns form a continuous edge](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/first-look.png) | [Open woodland, river corridor and a grove of giants](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/delta.png) |

| [Evening overlook](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/bluff.png) | [Shallows](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/reach.png) |
| --- | --- |
| [Looking along the valley in late light](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/bluff.png) | [Water, grass and shore stones](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/reach.png) |

The shallows revisit the [original river camera](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/river/reach.png) with a small change in aim. The shader filters narrow foam strokes before blending successive flow samples. Shore rocks use a continuous deposit field that leaves open stretches of bank. Surviving blocks still need dry ground and channel clearance.

The [upland view](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/ridge.png) turns away from the river to check overlapping tree heights and the glades between boulder formations.

[Tree heights against the ridge](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/ridge.png)

## Forested valley

| [First look](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/first-highbank.png) | [Revised skyline](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/highbank.png) |
| --- | --- |
| [The first line of massive crowns](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/first-highbank.png) | [Light breaks between massive trees beyond the river](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/highbank.png) |

[The higher camera](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/crossing.png) shows a long, straight-sided embankment. The river remains elevated over the surrounding low ground with all 604 ground meshes present. This pass leaves the drainage graph, water levels and floodplain geometry unchanged. From this height the transition from individual crowns to the distant stand is still distinct.

[Raised river crossing the valley](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/crossing.png)

## Camera poses

Use `--start-at=37612,25227` for the first valley and `--start-at=21629,20683` for the second. In diagnostics use `sky noon`, `sky pause`, `mode free`, then `diagnostics camera X Y Z yaw pitch`. For the evening shots use `sky golden` before setting the pose.

| View | Sky | X | Y | Z | Yaw | Pitch |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Open woodland | Noon | 37519 | 156 | 25271 | -1.237552 | -0.470694 |
| Upland sightlines | Noon | 37670 | -15 | 25232 | 0.889813 | -0.235386 |
| Evening overlook | Golden | 37652 | -8 | 25148 | 2.344470 | -0.180407 |
| Shallows | Noon | 37685 | -66 | 25185 | 2.201876 | -0.401361 |
| Forested valley | Golden | 21681 | 33 | 20768 | 1.052792 | -0.194466 |
| Raised crossing | Noon | 21512 | 109 | 20613 | -2.064254 | -0.422747 |

Captured at 1024 × 576 on Linux software Vulkan with Sharp, Low shadows, proxy canopy shadows and GPU vegetation. A temporary launcher held camera drawing and slowed simulation during startup, gave streaming extra time and counted active terrain entities with meshes. Both final landscape runs resumed drawing with 604 of 604 active ground meshes present. These checks cover still views after streaming. They do not measure native performance or establish that every tile will arrive on time while moving.
