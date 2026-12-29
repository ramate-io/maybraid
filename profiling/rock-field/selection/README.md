# Forest and rock performance check

Compare the head of [#1732](https://github.com/ramate-io/maybraid/pull/1732)
with `cca39ce06` on the M4 Pro. Keep fullscreen 1920 × 1080, Sharp, Low
proxy shadows, shared depth, retained GPU vegetation, rocks enabled and
VSync off. Use the previous benchmark's fixed poses, light and route.
Keep captures outside the repo. Leave renderer code unchanged.

1. Check Area 1746 twice from cold with `MAYBRAID_TREE_AUDIT=1` and
   `MAYBRAID_GRASS_AUDIT=draw`. Verify identical candidate sites at the
   same camera and no overflows. Record indirect counts after the last
   detail upgrade. Turn in place and return. Check dense grass, distant
   palm silhouettes, missing terrain and tile seams. Disable audits for
   timing.
2. Capture one short stationary Metal sample at the forest clearing,
   then the natural crag with default and `MAYBRAID_ROCK_DRAW=off`.
   Report total busy, prepass, opaque vertex and fragment, and shadows.
   Use the crag on/off delta for the 1 ms camera-draw target. Compare
   the forest with the previous 20.07 ms and the earlier 15.09 ms.
3. If stationary work improves with comparable visuals, run the
   previous four-waypoint Tracy walk once per revision. Compare FPS,
   p50/p95/p99, frames over 33 ms, drawable wait, Main App, physics
   and peak footprint. Exclude warmup and screenshot windows. Verify
   the same path and yaw. Record actor counts and thermal conditions.
4. Separately recheck the two previously protruding rock edges, including
   a player-sized sweep and traversal. Check for both invisible walls
   and penetration. Keep these checks outside the scored walk.

## Rock isolation

Set `MAYBRAID_ROCKS=on` throughout. Each optional `MAYBRAID_ROCK_DRAW`
value is read at startup. Use one at a time if the crag misses budget.

| Setting | Camera change |
| --- | --- |
| Unset | Back-face culling and filtered mineral noise |
| `off` | Skip only the rock camera draw. Keep generation, terrain, physics and shadow casters |
| `two-sided` | Disable back-face culling |
| `hash` | Restore procedural lattice hashing |
| `reference` | Combine two-sided drawing and procedural hashing |
| `no-detail` | Use neutral wash and deposit values |
| `no-receive` | Skip the directional shadow lookup on rocks |

## Implementation

- The camera tests an analytic envelope for each frond. Below a staggered
  14–18 pixel projected plant size, a branchless palm draws a single
  ten-leaf fan. Eligible cameras and shadow cascades retain separate rules.
- Grass selection tests a site's padded footprint before reserving lanes.
  Rotation and accumulated travel over two metres refresh the selection.
  The default bands are 24, 52 and 90 m. Projected height and a stable
  per-site variation adjust the first two. Blade counts taper within
  each bed toward a painted ground stroke. Existing terrain habitat
  colors remain beyond grass range.
- The rock material samples a 64 KiB repeating R8 lattice shared across
  views. Camera faces cull backs. Shadow silhouettes stay two-sided.
  Cached profile hulls use the same packed seed as the GPU. They require
  no camera residency or readback. The two loose chips remain visual only.

## Local validation

The [baseline](https://github.com/ramate-io/maybraid/commit/cca39ce0658ffff3f096d71eb611e39b6ab36715)
and [new implementation](https://github.com/ramate-io/maybraid/commit/735f034eab9cdfb4c29666f7432d75823d2b7c6f)
share the forest weights and structural recipes. The corrected
[cell sample](../variety/cells.csv) uses the runtime forest noise.

### Crag study

The production outcrop example used seed 43 with the same grass in both
images. In a rock-face crop covering x = 589…645 and y = 232…279 of the
960 × 540 images, the maximum change was one 8-bit channel level. A
separate two-sided capture with the new material matched the default
exactly in that crop. Moving grass differs outside it.

| Procedural and two-sided | Filtered and back-face culled |
| --- | --- |
| ![Reference crag](crag-reference.png) | ![Current crag](crag.png) |

### Area 1746

These are Linux software Vulkan diagnostics at **800 × 450**, Sharp, Low
proxy shadows and noon. The capture launcher temporarily disabled cameras
during startup and raised the world loading budget. Camera positions and
rotations matched the previous capture set at all four poses. Shared depth
was on. The four pairs had identical candidate inventories, identical
wood selection by band and zero reported tree overflows. The last clearing
sample includes the late tile upgrades.

| Camera | Foliage candidates | Selected before | Selected now |
| --- | ---: | ---: | ---: |
| Clearing | 42,421 | 20,047 | 4,950 |
| Grass height | 25,307 | 11,589 | 1,429 |
| Above crowns | 10,929 | 5,242 | 832 |
| Settlement edge | 13,869 | 6,331 | 523 |

The [counts split by band](counts.csv) measure selected records. A palm
fan can represent multiple fronds. These numbers do not measure shaded
pixels or predict Metal times. The new grass leaves more ground visible
at middle distance in this low-resolution comparison. Check that tradeoff
at 1080p because both systems use projected size.

The first grass audit at spawn reported 13,824 generated sites across
six spans before and after. Selected instances fell from 85,252 to 7,498
(4,977 near, 1,156 mid, 1,365 far). An independent cold launch with only
rock camera drawing disabled returned the same counts with zero overflow.
This is a startup sample, separate from the matched camera snapshots.
Selection can change as the view settles.

| Before | Current |
| --- | --- |
| ![Clearing before](../variety/noon-settled.png) | ![Clearing](noon-settled.png) |
| ![Grass before](../variety/noon-grass.png) | ![Grass](noon-grass.png) |
| ![Crowns before](../variety/noon-crowns.png) | ![Crowns](noon-crowns.png) |

[View from the settlement edge](fins.png) · [180° turn](turn.png) · [Return](return.png)

A separate run turned in place. The return matched the initial clearing
translation, rotation and all six tree counts. Grass was visible in both
directions. The reverse view shows foliage intersecting a roof. Settlement
exclusions in this pass apply to rocks only.

### Collision comparison

A separate local probe generated owner (0, 0) on dry, flat ground with
seeds 1 through 600. Of 3,044 blocks, 2,577 used a hull and 467 used a
small box. The probe cast local rays into the compiled Parry shapes and
compared the results with independently reconstructed triangles from
`stone.wesl` and the previous analytic box intersections.

The [ray table](collider.csv) groups hits by height in units of the block's
vertical half extent and transverse offset as a fraction of the old
collider's half width. Each test uses both directions on local X and Z,
at the center or both edges. The denominator includes forward, above-ground
intersections with both the old box and the reconstructed surface.

| Offset 0.9 | Comparisons | Old protrusions over 30 cm | New protrusions over 30 cm | New misses |
| --- | ---: | ---: | ---: | ---: |
| Height 0 | 23,569 | 2,783 | 0 | 1 |
| Height 0.5 | 16,206 | 6,280 | 147 | 0 |
| Height 0.8 | 4,301 | 2,640 | 71 | 0 |

Positive error means the collider extends past the surface. The last
two CSV columns are the 95th percentiles of signed error and its negative.
The sample stresses corners and ignores overlapping neighbors. Convex
hulls can still bridge recesses. The original two native problem spots
and player traversal need a separate check.

### Automated checks

The game built without the capture harness. Thirteen WESL variants
passed composition and Naga validation. The following ran 304 passing
tests with one manual benchmark ignored.

```sh
cargo test --locked --offline -p terrain-rock-field -p vegetation-tree-field \
  -p vegetation-grass-field -p vegetation-shaders --lib --test gpu_path --no-fail-fast
```
