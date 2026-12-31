# River backfill

Each pair shows [#1709](https://github.com/ramate-io/maybraid/pull/1709) above the experiment. See the [camera table](../river-scale/README.md#cameras) for the Tributary, Confluence and River bar views. Both runs use 32 base intervals per axis, the same world seed, tile extent, radius, camera and shader time. The table counts vertices across the captured scene.

Use two noise scales to lift bed material along both margins. Reduce relief on narrow channels, protect the thalweg and let only a seeded 15% of reaches at least 100 m across attempt alluvial bars. Local grade and sediment supply further limit these.

In a 2 m grid survey of two seed 71 patches, compare against this branch with ordinary channel fill disabled and all other settings unchanged. Of the previously wet samples in each patch, 15,358 of 54,339 and 5,822 of 19,656 became dry. The patches cover 900 × 520 m at (44650, 64800) and 600 × 900 m at (45280, 63680). These are local examples. The underlying coarse grid can still miss a narrow creek.

| View | Base | Backfill |
|---|---:|---:|
| [Creek · seed 42](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-backfill/tributary.jpg) | 330,908 | 330,908 |
| [Junction · seed 71](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-backfill/junction.jpg) | 402,002 | 401,942 |
| [Wide river · seed 71](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-backfill/bar.jpg) | 346,180 | 346,212 |

## Creek · seed 42

[Creek · seed 42 with #1709 above River backfill](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-backfill/tributary.jpg)

## Junction · seed 71

[Junction · seed 71 with #1709 above River backfill](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-backfill/junction.jpg)

## Wide river · seed 71

[Wide river · seed 71 with #1709 above River backfill](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/cliff-shores/river-backfill/bar.jpg)
