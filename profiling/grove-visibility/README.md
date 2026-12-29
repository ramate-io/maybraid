# Grove visibility and CPU work

The target is lower walking frame p95 and p99 at the same visual coverage.
Report CPU time, missed frames and memory alongside GPU timings. A modest
increase in GPU busy relative to legacy is acceptable if the player gets
better pacing. Use the same build for comparisons.

## Short native check

Use the M4 Pro, GPU retained, 1920 × 1080 fullscreen, Sharp, Low proxy
shadows, VSync off and `MAYBRAID_FOLIAGE_PATH=depth`. Leave terrain,
grass, actors and the streaming budget at game defaults.

1. Check the Area 1746 ground and canopy cameras on two cold launches.
   Compare `MAYBRAID_TREE_VISIBILITY=groves` against the default with
   `MAYBRAID_TREE_AUDIT=1 MAYBRAID_GRASS_AUDIT=1`. Match poses, sun,
   inventory and visible grass. Inspect a slow turn and a tree crossing
   a screen edge. Preserve any failure and exclude it from scoring.
2. Unset both audits and all draw skips. At the same forest pose, take
   a short Metal interval per visibility mode. Record camera selection,
   opaque vertex, opaque fragment, shadows and total GPU busy. Both modes
   use the new CPU bookkeeping and span lookup, so this isolates the finer
   camera test. Check the recorded `split_depth=true` and `split_crowns=false`.
3. Run one matched four-waypoint Tracy walk per backend, legacy and the
   default GPU path. Fix yaw throughout and exclude warmup and screenshots.
   Report frame p50/p95/p99, percent over 33 ms, Main App p95, Render App
   with and without drawable wait, extraction, preparation, grove cull,
   physics, collider transforms, peak footprint and actor counts. Save
   screenshots at identical poses and flag stalls during pipeline creation.

Optional, only if fragments still dominate, repeat the stationary interval
with `MAYBRAID_CROWN_BRUSH=atlas`. The experimental atlas changes painted
edges. Compare silhouettes before considering any speedup. Keep the other
settings fixed. See the [draw isolation guide](../grove-coverage/README.md)
for additional controls. The earlier 22.34 ms GPU busy measurement at
#1734 is historical context, not a same-build baseline.

## Where work goes

* CPU admission checks live reservation identities by hash. Resident totals
  and sparse buffer ends are folded together on first use after a change.
  The CPU constructs a frustum once per woody view. Exact repeated camera
  and light views can reuse span lists. Generation, pose uploads, projection,
  view kind, resolution, thresholds, wind bounds and forced rebuilds are
  accounted for. Time and lighting updates still reach the draw uniforms.
* Each visible grove writes two exclusive work ends into the existing
  32-byte record. A GPU invocation finds its sparse branch or leaf address
  by binary search, including when a grove has zero records of that kind.
  This reduces lookup work without changing the number of candidates.
* Within a grove the camera selector tests wind-expanded bounds of curved
  limbs and authored crown clusters before appending draw instances.
  Offscreen tests use the homogeneous W range to keep near crossings.
  A turn can invalidate the lists without causing a descriptor upload.
  Moving trees bypass rest-space tests. Analytic fronds and hanging sprays
  retain their separate rules. Light views still select off-camera casters.
* The optional brush stores signed coverage and pigment for 16 fan variants
  in three RG8 levels (168 KiB). One filtered lookup replaces the procedural
  fan brush. The default retains procedural foliage and allocates no atlas.
  The broadleaf body, grass, collision and shadows keep their existing paths.

The visibility test saves setup and vertex work on offscreen geometry.
It does not resolve in-frame overdraw. The split depth and color passes
remain responsible for that. No occlusion pyramid or temporal visibility
history is involved. This distinction matters when reading fragment times.

## CPU measurements

The supplied #1731 pair had identical 5.27 ms mean Render App time after
subtracting drawable wait. Main App p95 was 12.10 ms legacy and 13.18 ms
GPU. Collider transforms fell from 0.292 to 0.074 ms. Those results leave
open the costs of skeleton generation, residency changes, collision
promotion, pose updates and extraction. #1654 used different collision and
actor workloads. #1720's 6.17 and 6.99 ms were means.

A Linux unoptimized test used 1,387 pre-reserved synthetic tree fields with
46 inactive plant descriptors each. The table gives medians over nine
batches. The read measurement averages 100 repetitions per batch after
the first inventory query. The parent ran the same fixture.

| Catalog operation | Parent c50068240 | With cache and lease index |
| --- | ---: | ---: |
| Admit the entire batch | 62.097 ms | 2.510 ms |
| Six inventory queries, warm | 168.275 µs | 0.078 µs |

This measures CPU bookkeeping only. It excludes construction, reservation,
destruction, GPU work and scheduling. Reproduce with
`cargo test --locked -p vegetation-tree-field --lib forest_catalog_cost -- --ignored --nocapture`.

## Camera evidence

Both launches used the same local capture binary on software Vulkan at
800 × 450, Sharp, noon, Low proxy shadows, GPU retained and split depth.
The harness allowed 80 ms per frame for streaming, muted the camera during
fixed-step warmup and restored real time and rendering before capture.
Use these data for functional checks only. The normal game binary also
built without the harness.

The [camera counters](selected.csv) are read back after compaction. Each
row describes a camera dispatch, with `clusters=0` for whole-grove
selection and `clusters=1` for the new test. The audit copies 64 bytes
per camera dispatch asynchronously. There is no readback on frames that
reuse the lists. The table compares sums over all three bands, using the
last matching dispatch at each pose in the second pair of launches.

| Camera | Yaw, pitch | Visible groves | Wood, groves → clusters | Foliage, groves → clusters |
| --- | --- | ---: | ---: | ---: |
| [Forest return](noon-settled.jpg) | −2.45, 0.055 | 144 | 19,875 → 7,934 | 14,226 → 6,331 |
| [Ground](noon-grass.jpg) | −2.56, −0.12 | 56 | 12,540 → 3,679 | 7,176 → 1,987 |
| [Above crowns](noon-crowns.jpg) | 3.12, −0.31 | 17 | 9,048 → 2,913 | 3,708 → 1,184 |

At each pose, generation, span count, incoming branch and leaf counts,
camera translation and rotation matched. There was no list overflow.
Both catalogs reached 1,387 groves, 64,264 plants, 127,326 branches and
165,953 leaves with zero truncation. Grass had 2,166 generated sites
with positive height and 40,936 / 4,920 / 2,387 selected instances on
the first populated arrival readback in each run. This is a spot check.
The intermittent cold-start grass failure remains unconfirmed here.

Most rejected records were in the far band. At forest return the near
foliage count went from 159 to 151, while the far count fell from 13,531
to 5,933. Offscreen records already contributed few shaded pixels.
These counts cannot predict the change in opaque fragment time.

Each world image shows grove selection on the left and cluster selection
on the right. The first pair started capturing before both foliage pipelines
were ready, showed a different distant cliff, and exited before the final
image write. The published pair waited for the first split foliage draw,
allowed six more seconds of simulation and waited for the final file.
Mean absolute differences across RGB channels in the original 8-bit PNGs
were 0.58 at forest return, 1.07 on the ground and 0.54 above the crowns.
Wind and simulation time can differ. Small differences over a frame do not
rule out individual missing branches. Vegetation still appears detached
against the distant cliff in places on both sides.

## Brush comparison

The [oak canopy](oak-canopy-detail.jpg) and [full oak](oak-close.jpg)
show procedural paint on the left and the optional atlas on the right.
The tree playground used the same Braid Oak, camera settings and review
lighting, with wind disabled. Both runs selected the same 15 leaf records.
The coarse silhouette is similar. Look at the smaller gaps between sprays
and their tips for differences. This test isolates brush appearance and
does not establish an improvement on Metal.
