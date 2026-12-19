# Broadleaf coverage experiment

`MAYBRAID_FOLIAGE_PATH=depth` remains the default for single-sample
cameras. Set it to `core` to test solid broadleaf interiors. This requires
GPU selection and one sample. CPU selection retains the ordinary split
draws at one sample. MSAA retains the single pass. The caster paths,
collision, terrain, stands and grass density are the same for both modes.

## Short M4 Pro check

1. Check two cold launches at the saved Area 1746 grass camera with
   `MAYBRAID_GRASS_AUDIT=1`. Compare foreground cover and the settled
   receipts below. Preserve any failure with the camera snapshot and log.
2. Unset the audit and all skip flags. Use the same release binary for a
   stationary Metal interval each of `depth` and `core`. Use the previous
   Area 1746 forest camera, fixed sun, GPU retained, fullscreen 1920 × 1080,
   Sharp, Low proxy shadows and VSync off. Check the first foliage draw
   for `split_depth=true` in both and `split_crowns=true` only in `core`.
   Wait for pipeline compilation and streaming. Compare matching poses,
   tree inventories, grass and screenshots outside scoring.
3. Compare GPU busy, opaque vertex and fragment, shadows and selection.
   Include every foliage draw. Look for lost sky gaps, detached crowns,
   disappearing ground cover and shader stalls. Reject incomplete coverage.
   [#1734](https://github.com/ramate-io/maybraid/pull/1734) measured
   22.34 ms GPU busy with grass. Use the same-build control for decisions.
4. Only if the candidate wins with acceptable visuals, run the previous
   four-waypoint walk once per backend, legacy and the winning GPU mode.
   Compare median, p95, p99, frames over 33 ms, drawable wait, peak memory
   and collider transforms. Keep actor counts and screenshots with the results.

## Reading receipts

With the audit enabled, population logs count tile dispatches. The renderer
asynchronously copies 92 bytes per sampled view on its first ready frame
and every 60 ready frames thereafter. No readback or extra selection atomics
are enabled by default. Do not score audit runs.

* `spans` and `sites` describe the visible inputs. `live` counts sites with
  positive height and `generated` counts the GPU-populated subset.
* `selected`, `overflow` and `indirect` are GPU counts for near, mid and
  card lists. The indirect counts should match selection less overflow.
* `prior_draw_calls` counts encoded indirect calls since the previous
  receipt, including zero-instance draws. The first sample can be zero.
  If indirect counts are positive but later receipts show no calls,
  inspect presenter visibility, phase membership and pipeline readiness.
  Encoded draws alone cannot establish pixel coverage.

## Isolating costs

Use one `MAYBRAID_SKIP_CAMERA_DRAWS` value per diagnostic launch.
These change the image. Timing differences overlap and cannot be added.

| Value | Effect |
| --- | --- |
| `body` or `fringe` | In `core`, omit that broadleaf range from both depth and color. |
| `coverage` | Replace split foliage cutouts with solid depth. Later shading sees different occlusion. |
| `lighting` | Keep split coverage and emit flat albedo instead of visible paint, light, shadow reception and fog. |
| `foliage` | Omit all camera foliage draws. Selection and casters still run. |

The new markers are `grove/crown-body-depth`, `grove/crown-fringe-depth`
and `grove/crown-visible`. Ordinary foliage still uses
`grove/foliage-coverage` and `grove/foliage-visible`. The body writes
depth first. The fringe tests the brush mask. All foliage coverage
finishes before equal-depth color. A pipeline readiness check precedes
the first depth write.

## Buffer layout

Each selected record appends to one end of one existing per-band list.
Ordinary foliage starts at zero. Broadleaf crowns start at the last
slot. Each input emits at most once and capacity covers the dense input
count. The ordinal guard runs before sparse address translation. No
second descriptor store, CPU sort or count readback is required.

| Three consecutive indirect slots | Range |
| --- | --- |
| 0–2 | Wood |
| 3–5 | Ordinary foliage |
| 6–8 | Broadleaf body |
| 9–11 | Broadleaf fringe |
| 12–14 | Combined broadleaf color |

Both crown depth draws and the color draw address the same instances,
index buffers and vertex entry point. Each band reuses ring and fan
vertices. The smaller body preserves the lower branch attachment.

## Geometry check

The CPU mirror sums absolute projected triangle areas on the XY, YZ and
XZ planes for 128 seeds, each with both upright and flattened crowns.
It counts overlaps before depth testing, discard and lighting. The test
also checks that the lower attachment remains fixed.

| Band | Area relative to depth | Index count under depth → core | Distinct core indices |
| --- | ---: | ---: | ---: |
| Near | 76.63% | 432 → 384 | 132 |
| Middle | 75.25% | 228 → 156 | 64 |
| Far | 74.97% | 120 → 120 | 46 |

These are geometry measurements. A covered pixel can still cost more
with a solid body, and actual vertex reuse depends on hardware. The
native check above determines whether the additional draws pay off.

## Area 1746 captures

All three pairs show `depth` on the left and `core` on the right. Both
launches used the same capture binary, 800 × 450 Sharp, noon, Low proxy
shadows and software Vulkan. The local capture harness increased the
streaming budget to 80 ms and paused camera rendering during fixed-step
warmup. It restored real time and camera rendering before screenshots.
These captures preceded the final grass queue refinement that reuses a
matching bin. They use the committed crown rendering code. The normal
game binary was also built without the harness.

| Pair | Free camera position | Yaw and pitch |
| --- | --- | --- |
| [Forest](noon-settled.jpg) | 1763, −347.5, 1053 | −2.45, 0.055 |
| [Foreground](noon-grass.jpg) | 1746.8, −350.35, 1040 | −2.56, −0.12 |
| [Above the crowns](noon-crowns.jpg) | 1782, −325, 1030 | 3.12, −0.31 |

Recorded camera translations and rotations match exactly for each pair.
Both runs reached 1,387 groves, 64,264 plants, 127,326 branch records and
165,953 leaf records with zero truncation. GPU logs confirmed the split
crown draw only on the candidate. The first populated grass selection
in each launch had 13,824 sites, 2,166 generated sites with positive height
and 40,936 / 4,920 / 2,387 selected instances. Indirect counts matched
with zero overflow. This sample is from the arrival camera before the
three poses. The short capture did not span a second 60-frame receipt
on that view. Foreground grass is visible in the images. A native cold
launch is still needed to investigate the intermittent loss.

The smaller shell reveals more wood and changes the gaps between
clusters. Distant vegetation appears detached against some cliffs in
both modes. Wind and simulation time can differ across launches.
