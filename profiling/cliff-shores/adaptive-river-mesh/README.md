# Adaptive river mesh

Each pair shows [#1709](https://github.com/ramate-io/maybraid/pull/1709) above the experiment. See the [camera table](../river-scale/README.md#cameras) for the Tributary, Confluence and River bar views. Both runs use 32 base intervals per axis, the same world seed, tile extent, radius, camera and shader time. The table counts vertices across the captured scene.

Refine the terrain and water together near the channel margins. Indexed triangles share vertices and smooth normals. River tiles render the free surface with submerged edges. CPU time and triangle counts can increase even when fewer vertices are submitted. The 64-interval column uses the original mesher at twice the horizontal resolution in each direction.

| View | Base | Adaptive | Base at 64 intervals |
|---|---:|---:|---:|
| [Creek · seed 42](tributary.jpg) | 330,908 | 250,226 | 1,315,912 |
| [Junction · seed 71](junction.jpg) | 402,002 | 356,744 | 1,609,764 |
| [Wide river · seed 71](bar.jpg) | 346,180 | 217,003 | — |

## Creek · seed 42

![Creek · seed 42 with #1709 above Adaptive river mesh](tributary.jpg)

## Junction · seed 71

![Junction · seed 71 with #1709 above Adaptive river mesh](junction.jpg)

## Wide river · seed 71

![Wide river · seed 71 with #1709 above Adaptive river mesh](bar.jpg)

## Reading the comparison

Both small tributaries become visible at the top of the junction. The upper left one is still faint. A steep cut bank and the angular junction stand out more clearly. The creek loses most of the repeating sawtooth along its bank.

All three captures use uniform LOD. The wide river frame has 50 meshes compared with 51 in the original, with all 36 terrain tiles present in each. The junction frame took 372 seconds to settle in a debug software renderer compared with 188 seconds for the original. Other jobs ran concurrently, so a controlled CPU profile is still needed. The capture preceded a fix to normals on mixed-LOD edge walls.
