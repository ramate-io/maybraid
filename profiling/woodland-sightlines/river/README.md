# Where the woodland meets the water

The [later overlooks](../overlooks/README.md) revisit this channel with filtered foam and a wider view of both banks.

These are Discovery captures from the riverbank integration. To visit this reach, run the game with `--start-at=37612,25227`. Discovery uses world seed 42 and the default drainage seed 127. The Durham playground sets both seeds together, so entering 42 there can produce a different river network.

The free camera moves through the same reach during a single session. Patches stream as the view moves. The launch used 1024 × 576, Sharp, Low shadows, proxy canopies and software Vulkan. A temporary launcher held the camera and clock back during startup and allowed extra streaming time. These are visual checks with no native performance measurements.

## What to check

The channel should remain open, with rock groups at the waterline and occasional tall reeds on the dry side. Ground cover uses the same 33 × 33 samples as its elevation grid. Distant tree stands have a coarser grid. Both can miss very narrow inlets. Structural shore rocks sample the composed terrain and water directly.

With `MAYBRAID_ROCK_STATS=1`, the initial 81 patches reported 621 structural blocks. Before the first camera change the log recorded 105 shoreline stones and 30 shelf blocks. These counts cover the streamed neighbourhood. Only a subset is visible from each viewpoint.

## Free camera

Run `sky noon`, `sky pause`, `mode free` and then `diagnostics camera X Y Z yaw pitch` with diagnostics enabled.

| View | X | Y | Z | Yaw | Pitch |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Tree at the waterline](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/river/rock.png) | 37640 | −99 | 25216 | 1.570796 | −0.165149 |
| [Stones in the grass](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/river/pair.png) | 37633 | −99 | 25257 | 1.176005 | −0.107279 |
| [Reed margin](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/river/reeds.png) | 37647 | −88 | 25245 | 1.95 | −0.56 |
| [River bend](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/river/reach.png) | 37685 | −66 | 25185 | 2.198633 | −0.406736 |

| Reeds and flowering grass | Two shore blocks |
| --- | --- |
| [At the base of the tree](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/river/rock.png) | [Two stones above the wet column](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/river/pair.png) |
| [Reed margin from above](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/river/reeds.png) | [Bend after holding the camera still](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/river/reach.png) |

## Visual issues to track

The upper part of the wide view still shows gaps behind the channel after holding the camera still for more than 13 simulation seconds. Some distant trunks and boulders appear suspended. The shallow water also shows angular white lines. These images cannot establish whether the far terrain issue is from mesh residency, culling, or the capture environment.
