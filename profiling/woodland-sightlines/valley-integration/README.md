# Discovery river valleys

These are in-game views from [421d1039f](https://github.com/ramate-io/maybraid/commit/421d1039ff13c8fb13cb7285d6ade3352402a002). The left column uses the [published woodland overlooks](../overlooks/README.md) from [#1741](https://github.com/ramate-io/maybraid/pull/1741). The right column repeats each camera pose and sky setting with the integrated hydrology.

## Crossing

The long raised embankment disappears in the first view. The channel now follows the low ground through the stand. The old golden-hour camera looks across the top of the new valley and shows a large, flat cliff on the right. The lower camera below keeps the same X and Z and looks upstream from 243 m closer to the water.

| Woodland baseline | Integrated valleys |
| --- | --- |
| [Raised crossing](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/crossing.png) | [River below the forest](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/crossing.png) |
| [Old golden-hour view](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/highbank.png) | [Exposed right wall](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/highbank.png) |

[Looking upstream at golden hour](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/upstream.png)

| [Terrace](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/terrace.png) | [Downstream meadow](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/meadow.png) |
| --- | --- |
| [High terrace above the water](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/terrace.png) | [Open bend below the cliffs](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/meadow.png) |

[Water level view](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/bend.png) shows the abrupt left bank and the transition to a shallower right bank. Some trees appear perched on steep rock.

## Second inlet

The original shallows camera now looks down on the inlet from far above it. A narrow fin of land remains alongside the drop. The stand in the distance also has a visible transition between levels of detail.

| Woodland baseline | Integrated valleys |
| --- | --- |
| [Original open woodland](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/delta.png) | [Lower inlet at noon](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/delta.png) |
| [Original shallows](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/reach.png) | [Looking down on the inlet and ridge](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/reach.png) |
| [Original evening overlook](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/overlooks/bluff.png) | [Inlet in evening light](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/bluff.png) |

| [Inlet near water level](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/shallows.png) | [Looking up the falls](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/falls.png) |
| --- | --- |
| [Shallows and deposited stones](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/shallows.png) | [Drop between the cliff and the thin wall](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/falls.png) |

The sharp wall on the right is visible both from above and from the foot of the falls. The crest and white streaks across the falling water still look abrupt.

## Capture details

The game used software Vulkan on Linux, a 1024 × 576 window, Sharp rendering, Low shadows, proxy canopy shadows and GPU vegetation. A temporary launcher held the 3D camera during startup, capped simulation steps and allowed 80 ms for scene spawning. The game wrote the images from the gameplay render target without the HUD. Each selected shot had 604 active terrain meshes out of 604 from the request through readback. The camera position, yaw and pitch were read back from the game at each request. These are stills after streaming. They do not measure native performance or streaming latency.

Use fresh saves and start the game with `--agent-diagnostics --agent-exclusive --agent-pipe -` and the appropriate `--start-at` value. Use `21629,20683` for valley, `37612,25227` for woodland and `37415,25398` for cascade. Set `MAYBRAID_RESOLUTION=1024x576`, `MAYBRAID_VISUAL_STYLE=sharp`, `MAYBRAID_SHADOWS=low`, `MAYBRAID_CANOPY_SHADOWS=proxy` and `MAYBRAID_EXPERIMENT_TREE_FIELD=gpu`. After loading, use the following JSON lines, substituting the pose and sky from the table. Allow streaming and canopy rendering to settle before sending the screenshot command.

```jsonl
{"cmd":"console","line":"sky noon"}
{"cmd":"console","line":"sky pause"}
{"cmd":"console","line":"mode free"}
{"cmd":"wait","secs":0.5}
{"cmd":"console","line":"diagnostics camera 21512 109 20613 -2.064254 -0.422747"}
{"cmd":"wait","secs":1}
{"cmd":"console","line":"diagnostics camera"}
{"cmd":"screenshot","path":"crossing.png"}
```

| View | Start | Sky | X Y Z yaw pitch |
| --- | --- | --- | --- |
| [crossing](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/crossing.png) | valley | Noon | `21512 109 20613 -2.064254 -0.422747` |
| [highbank](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/highbank.png) | valley | Golden | `21681 33 20768 1.052792 -0.194466` |
| [upstream](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/upstream.png) | valley | Golden | `21681 -210 20768 1.205 -0.36` |
| [terrace](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/terrace.png) | valley | Noon | `21464 -361 20748 -1.596813 -0.247551` |
| [bend](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/bend.png) | valley | Noon | `21638 -425 20657 -1.89 -0.112` |
| [meadow](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/meadow.png) | valley | Noon | `21852 -375 20810 -2.28287 -0.139858` |
| [delta](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/delta.png) | woodland | Noon | `37519 156 25271 -1.237552 -0.470694` |
| [reach](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/reach.png) | woodland | Noon | `37685 -66 25185 2.201876 -0.401361` |
| [bluff](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/bluff.png) | woodland | Golden | `37652 -8 25148 2.344470 -0.180407` |
| [shallows](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/shallows.png) | woodland | Noon | `37685 -442 25189 -1.14 -0.11` |
| [falls](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/valley-integration/falls.png) | cascade | Noon | `37415 -420 25398 2.15 0.19` |
