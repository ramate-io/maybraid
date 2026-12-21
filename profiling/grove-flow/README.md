# Continuous grass and shared camera depth

## What changed

A streamed grass tile still carries nine habitat IDs, a layer seed, four
ground weight vectors and a 33 × 33 height grid including the border.
Every tile shares one recipe table. No CPU blade list is built for this
path. The compute shader chooses the habitat in a warped world-space field
and keeps the generating site in its owner tile. Neighbors agree on their
shared inputs. The 2,304 reserved candidate addresses per tile are unchanged.

Meadow, tall grass and coral fill the two bed layers at full tile coverage.
Terrain holes and steep slopes still reject sites. Vigor varies height and
pigment across these beds. Dry grass and scrub keep open spaces. Accents
and ferns can still form distinct clumps. Each site scatters roots in its
own tangent frame. The 4, 16 and 64 blade prefixes reach across the bed.
The camera thins those prefixes within sites using a stable fractional
rounding decision. Each prefix reserves one contiguous block of list
entries with one atomic add. Distant ground strokes reserve separately.

Single-sample world cameras with a compatible depth-only prepass now put
tree depth ahead of surface shading. This lets depth testing reject hidden
terrain and other surfaces earlier. The color draw still owns the local
coverage fallback until the camera actually encodes leaf depth. The terrain
edge filter keeps the foreground line and a lighter background line.

One 3D sample of the crown wash can settle some depth tests. The second
sample and tip have known ranges. The coverage shader evaluates the two
extremes and only skips the dependent lookup if both yield the same sign
with a rounding margin. The visible color shader still evaluates both
samples. This preserves the cutouts without reducing the geometry budget.

## Short native check

Use one release binary at 1080p Sharp, Low proxy shadows, retained GPU
vegetation, split foliage depth and VSync off.

1. Start cold at Area 1746 with `MAYBRAID_GRASS_AUDIT=draw`. Check the
   camera, grass spans, 9,216 population candidates at the benchmark
   four-tile pose, nonzero indirect counts and zero overflows. Repeat
   once. The candidate count includes rejected sites. Verify the image.
2. Disable audits. Compare the default with `MAYBRAID_WORLD_RENDER=local-depth`
   at the same pose and sun. Confirm `tree depth encoded in camera prepass`
   only on the default. Measure total GPU busy, depth, opaque fragments,
   vertices and shadows. Check foliage against cliffs and parting near trunks.
3. If coverage holds, do one fixed-yaw walk per configuration. Compare
   frame p95/p99, drawable wait, Main App and footprint. Keep screenshots
   outside scored windows. Both use the new beds. For the previous grass
   distribution use `dc6de957a`, matching depth settings.

See [the world opaque controls](../world-opaque/README.md) for diagnostic runs.

## Visual checks

The [ecology capture suite](../../maybraid/world/layers/vegetation/tree-field-playground/README.md)
uses nine independent 100 m tiles, fixed wind and software Vulkan at 960 × 540.
The overview holds density and LOD fixed. The eye-level cameras use normal
near and mid settings and extend the review horizon to 450 m. The black grid
is a diagnostic overlay in the habitat map.

| Study | Views |
| --- | --- |
| All meadow | [Eye level](dense-edge.png) · [Overview](dense-overview.png) |
| Mixed meadow, dry, tall and monster grass | [Before crossing](meadow-edge.png) · [After crossing](meadow-crossed.png) · [Source grid](meadow-habitat.png) |
| Coral and meadow | [Overview](coral-overview.png) · [Eye level](coral-edge.png) |

## Area 1746

These are full-game visual checks with Sharp, Low proxy shadows, fixed
noon sun and software Vulkan at 800 × 450. The capture harness muted the
camera while streaming and raised the spawn budget. The previous build
(`dc6de957a`) used explicit shared depth. The current build used the new
default. Both logged the camera prepass draw. Camera poses and the audited
wood and foliage counts at generation 1523 matched for all three views.

| Camera | Previous | New |
| --- | --- | --- |
| Low grass | [Earlier](previous-noon-grass.png) | [Current](noon-grass.png) |
| Forest | [Earlier](previous-noon-settled.png) | [Current](noon-settled.png) |
| Elevated | [Earlier comparison](../grass-beds/noon-crowns.jpg) | [Current](noon-crowns.png) |

The forest has more undergrowth beneath the crown and the low grass view
still has patches of open earth. Small plants against the distant cliffs
remain conspicuous. The initial player view reported six population spans
(13,824 candidates), no authored sites and zero overflow on both builds.
This is a different pose from the four-span native benchmark. These checks
cannot establish cold-start reliability or performance on Metal.

The forest capture preceded a cleanup that made full occupancy explicit in
the shared table, kept tall bed ranks uniform and expressed the upper cutout
bound through the same function as the lower bound. The ecology captures
use the final source at `56769946d`.

## Shader checks

Local software Vulkan probes exercised 1,048,576 synthetic inputs each.
No sampled root exceeded its radius, left the tangent plane beyond
0.00001 m or moved its support point outside the owner cell. At 72% of
16 lanes the average was 11.52. The crown bounds settled 408,961 of the
synthetic signs early with zero incorrect decisions. That fraction depends
on the input distribution and does not predict frame time.
