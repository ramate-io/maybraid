# Forest fragment cost

The #1731 M4 Pro handoff reported 30.18 ms for **all** opaque fragments at
Area 1746 and 25.24 ms less elapsed frame time in a separate foliage-off
check. These measurements overlap. Measure the complete frame before
selecting a path for release.

## Short native check

Use one release binary with the same Area 1746 pose, sun and settled
streaming state as #1731. Use GPU retained vegetation, 1920 × 1080
fullscreen, Sharp, Low proxy shadows and VSync off. Leave both skip
variables unset. Warm each path, take screenshots outside scoring and
record a short stationary Metal interval for each launch.

| `MAYBRAID_FOLIAGE_PATH` | What to compare |
| --- | --- |
| `reference` | Procedural camera shader. This includes the new caster cull, so use the frozen revision for an exact #1731 baseline. |
| `single` | Change in cost when two filtered samples replace eight lattice hashes on broadleaf fragments |
| `depth` | Net effect of repeating vertex work and testing coverage before lighting. Check for `split_depth=true` on the first foliage draw. |

Record GPU busy, opaque fragment, opaque vertex, tree selection and shadow
time. Compare the **sum of costs across both foliage draws** using markers
`grove/foliage-coverage` and `grove/foliage-visible` where available.
An equal-depth test allows early rejection. Driver scheduling and depth ties
can still change how much work executes. Reject missing foliage or grass,
new holes, mismatched camera poses and incomplete pipeline warmup. If the
split path loses, keep the single-pass result for comparison.

Then run just two scored walks on the same four-waypoint #1731 route,
legacy and the best GPU candidate. Report frame p50/p95/p99, frames over
33 ms, drawable wait, CPU timings, physical footprint and admission errors.
Keep the matched frames and note differing actor counts.

## Optional isolation

Use one change per launch and keep the other settings fixed. Comma-separated
values are accepted. The differences are non-additive.

| Variable | Value | Effect |
| --- | --- | --- |
| `MAYBRAID_SKIP_CAMERA_DRAWS` | `foliage`, `wood`, `grass` | Suppress camera submissions, keeping selection and shadow queues |
| same | `pom`, `crack-pom`, `grass-pom` | Skip both terrain marches or just one. Surface meshes and underlying material remain. |
| same | `bark-pom` | Skip only near wood relief |
| same | `stands` | Hide the non-casting distant meshes. Includes visibility and queue savings. Ground sampling and material allocation still run. |
| `MAYBRAID_SKIP_SHADOW_DRAWS` | `foliage`, `wood` | Skip only those tree casters. Keep cascade selection and camera draws. Changed receiver shading can affect total frame time. |

## Coverage checks

The CPU projection test samples 16,384 points on a projected crown at
each size. The signed difference in filled area against the procedural
reference stayed below one percentage point.

| Projected size (px) | 8 | 25 | 75 | 110 | 235 | 500 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Change in filled samples | 0 | +37 | −1 | −44 | −99 | −99 |

A separate Vulkan compute check ran the grass habitat function on the same
world position and candidate ID from both sides of 64 seams per axis,
including negative coordinates. All 65,536 comparisons on each axis picked
the same world tile. This checks stencil addressing. It does not exercise
live streaming or prove blade density parity.

The distant stand grid remains a contact risk. A CPU probe used the
seed-42 base terrain, a 6 × 6 elevation grid and all 144 jittered candidates
per cell on each 32 × 32 grid centered at the origin. Positive error means
interpolated height above the sampled surface. The three footprints differ.

| Patch width | p95 signed error | Candidates over 3 m high / 147,456 |
| --- | ---: | ---: |
| 160 m | 1.04 m | 0 |
| 320 m | 3.98 m | 15,046 |
| 640 m | 13.69 m | 50,315 |

The folded stand extends 30% of tree height below the root. Three meters
is the burial allowance for a 10 m tree. These counts precede site rejection
and omit local terrain modifications, mesh simplification and streaming.
They do not count floating trees in the rendered world.
