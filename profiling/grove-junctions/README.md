# Grove junctions and distant stands

## What to inspect

* At a fork, follow the thickest continuous limb through the bend. Where
  two equal-detail tubes meet they share ring vertices, including under
  wind. Secondary limbs have recessed collars. Each tube is closed so
  mixed polygon counts can leave a small step without exposing a hollow
  tube. Offset attachments keep their original positions.
* On the ridge north of spawn, follow a tree as the camera orbits. The
  foot of its folded strip should stay on the sampled site. Check
  silhouettes against the sky and watch for changes at stand boundaries.
  The wider cells inherit a subset of sites. The selected neighborhood,
  height estimate and visible population can change across levels.

## Terrain probe

For each span, a local CPU probe evaluated the 12 × 12 candidate sites on
each of 32 × 32 cells around the origin (indices −16 through 15). It used
the nested child-site and jitter math in the stand shader and sampled
Durham `TerrainSdf::new(42, 500.)` with all modulations. The probe compared
bilinear height against the same terrain function evaluated at each site.
It included the new quantization and tested before density selection.

| Span | Heights per patch | Signed error p95, before → after | Sites more than 3 m high, out of 147,456 |
| --- | --- | --- | --- |
| 160 m | 36 → 36 | 1.04 → 1.04 m | 0 → 0 |
| 320 m | 36 → 81 | 3.98 → 1.63 m | 15,046 → 303 |
| 640 m | 36 → 144 | 13.69 → 3.34 m | 50,315 → 10,044 |

This measures interpolation error on a sample terrain. Mesh simplification,
the buried part of the stem and the choice of visible sites all affect
actual contact. The worst remaining 640 m sample was 10.29 m high.

## Cost checks

Use the [short foliage comparison](../grove-fragments/README.md#short-native-check)
on the parent revision first. Keep its winning path fixed when comparing
this change. Check wood vertex and shadow time, then check a north-facing
ridge with and without `MAYBRAID_SKIP_CAMERA_DRAWS=stands`. Include a
streaming interval for CPU patch generation. The wider grids cost additional
terrain queries on creation. The material uniform, branch descriptor,
stand vertex count and draw count are unchanged. Root caps reuse tube
vertices and add 6, 4 and 2 triangles per near, middle and far segment.

## Visual checks

Left shows [the parent](https://github.com/ramate-io/maybraid/commit/5a6256556f6d659581f16aadc68fcd923611d4f1).
Right shows the changed renderer. The two launches returned identical global
camera positions and rotations for each pair. The game ran on software
Vulkan at 800 × 450, Sharp, Low proxy shadows, GPU vegetation, noon paused.
A local capture harness raised the scene spawn budget to 80 ms and muted
3D drawing during streaming on frames 60–419 with a 60 Hz simulation step.
Drawing and normal timing resumed before screenshots. Use a normal release
binary for profiling. These views exercise lower screen-space detail than
1080p.

### Area 1746

Start at XZ (1746.8, 1037.9) and use free camera
`diagnostics camera 1799 -327 1088 0.55 -0.62`. Follow the long exposed
branch to the right and the shorter elbow near the bottom edge. Captured
before the final adjustment to distant stand lighting.

![Overhead branch comparison](canopy.jpg)

### Origin ridge

Start at XZ (0, 0). After restoring the camera, the final ridge run
waited four extra simulation seconds before the first comparison.
An earlier run had visible missing terrain at the start despite 687 chunk
additions. A later return to the same east-facing camera filled in the gap.
The following views show the settled ridge. Streaming in motion still
needs a native check.

`diagnostics camera 0 100 0 0 -0.13`

![Ridge at 100 m elevation](crest.jpg)

`diagnostics camera 0 420 0 0 -0.26`

![Ridge at 420 m elevation](north.jpg)

### Looking up the slope

Candidate only, `diagnostics camera 0 4 0 -2.13 1.01`. This view shows an origin
tree. The reported camera pose was unavailable. The central fork still
has a visible green seam. Sharp bends and flat-ended stubs remain visible.
The checks above establish coincident rings and closed tubes. A single
smooth surface across multiple intersecting limbs remains future work.

![Candidate trunk and branches on the origin slope](trunk.png)
