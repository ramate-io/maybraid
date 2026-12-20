## Compact visual studies

Run the production recipes on the flat playground stage with the same GPU
ownership and shader modules used in the world.

```bash
MAYBRAID_CAPTURE_DIR="$HOME/grove-studies" MAYBRAID_CAPTURE_FILTER='study-*' \
  cargo run --locked -p vegetation-tree-field-playground
```

Each 200 m scene uses four distinct 100 m origins. Select either view with
`study-<name>-overall-gpu` or `study-<name>-edge-gpu`. The 1.7 m eye views
include a terracotta 1.8 m scale post. The post is separate from vegetation.
The wilderness overview looks across the stand from within grass draw range.

| Scene | Forest recipes |
|---|---|
| ancient | Jungle Massives with Common Tufts |
| conifer | Christmas Taiga and Conifer Massives with Common Tufts |
| meadow | Temperate Lower Massives with Common Tufts |
| wilderness | Two Tall Grass and two Monster Grass tiles |
| spiritual | Temperate Lower Massives with coral Braid Grass |

`study-sope-skeleton-close-gpu` isolates a massive Sope with its collision
geometry and omits foliage. The inventory records the original placement.
Studies use four initial warmup frames and eight ready frames at 1600×900.
Capture waits for stage assets, pipeline completion, uploads and exact catalog
counts. Grass-only scenes skip the tree selection check. This is visual review.
Use [the native profiling procedure](../../../../../profiling/grove-integration.md)
for timing.

## Integrated recipe review

The `integrate-*` opt-in captures exercise 600 m patches of Conifer Massives
and Riparian Mix, a 300 m Orchard and a 600 m layered mixed patch.
A solid 600 m Orchard exceeded the adapter’s 128 MiB storage binding limit.
The smaller scene preserves the full density of its nine source tiles. Each overview/edge pair
shares the same source catalogs. The mixed scene contains 36 distinct woody
tiles (Rolling Oaks, Conifer Sapling, Riparian Mix, Palm Shade, Orchard and
Dryland), with 36 Common Tufts and 36 Spotty Bushes tiles at the same world
origins. Every layer uses the actual authored recipe and the production wrapper
components; grass remains compact GPU tuft input. No source trees are cloned or
rescaled. `integrate-oak-bark-gpu` and `integrate-sope-bark-gpu` frame a thick
actual wood segment of an isolated source plant. These two material studies
omit foliage to show the original skeleton and bark unobstructed.

`integrate-groundcover-edge-gpu` uses a smaller 200 m fixture (four tree tiles,
four Common Tufts tiles and four Spotty Bushes tiles), viewed from 1.4 m above
the real source ground cover.

Use `MAYBRAID_CAPTURE_FILTER='integrate-*'` with the existing capture command.
The stage reuses its meadow material and sky entity across art shots, and capture
readiness additionally waits for visible stage meshes/materials and the grass
admission queue. GPU pipeline/submission readiness and original PNG readback
checks still apply. These are visual review scenes, not performance benchmarks.

The historical inventories below describe the original pilot revision. Current
Orchard and other woody types now use authored GPU catalogs too, including their
colliders; current exact counts are recorded per capture. The mixed GPU fixture
therefore no longer leaves an Orchard legacy quadrant.

# Species-preserving grove pilot (#1670)

This pilot compares the original authored composition with an upgraded GPU
surface treatment. Species, varietals, counts, poses, structural endpoints and
source ancestry are the comparison boundary; identical kit shading and pixel
parity are not goals. The final Hermite wood, analytic palm, lighting and wind
changes still require the final fresh capture set. An isolated directional
shadow proof has shown custom GPU casting and receiving; it does not establish
point/spot-light support or native-hardware performance. Commands and assertions
below describe the fixtures and checks; consult the capture report for results.

The `pilot-*` capture fixtures grow **Palm Shade**, **Jungle Massives**, and
**Temperate Lower Massives** through `ForestGroveRecipe::uniform(...).grow(...)`.
Their defaults remain authoritative: cellular grove noise seed **1337**, **32**
world tree variants, a **100 × 100 m** footprint, and `FlatTerrainSample::default()`.
No recipe distribution or plant placement is overridden for the demonstration.

Individual Palm Shade and Temperate Lower Massives fixtures use world origin
**(0, 0, 0)**. Jungle Massives uses **(1600, 0, 1800)**, selected by the
reproducible ignored `scout_pilot_inventory` test because it contains all three
authored species. The mixed fixture uses:

| Grove | Tile origin (x, y, z), metres |
| --- | --- |
| Palm Shade | (1700, 0, 1800) |
| Jungle Massives | (1600, 0, 1800) |
| Temperate Lower Massives | (1600, 0, 1900) |
| Orchard (not migrated) | (1700, 0, 1900) |

The runtime writes a `.inventory.txt` beside each PNG, including actual species,
varietals, plant count, and every plant pose. The inventory test fails unless the
individual demonstration contains a palm and **Sope's Banyan**. A recipe's possible
species are not counted as coverage.


Recorded individual-fixture inventory (the regression test checks actual growth):

| Fixture | Species inventory |
| --- | --- |
| Palm Shade | Waialea Palm 2 (Lower); Date Palm 2 (one Cluster, one Shade) |
| Jungle Massives | Honu Banyan 1; Sope's Banyan 1; Jungle Storybook 1 |
| Temperate Lower Massives | Braid Oak 2; Storybook 10; Rory's Head-Trained 1 |

The mixed fixture contains 3 palms, 3 Jungle Massives plants, 7 temperate plants,
and 75 Orchard plants. Its actual per-species inventory is written with each shot.

## Reproduce

From the repository root, with the usual project toolchain:

```sh
cargo test -p vegetation-tree-field-playground demonstration_has_actual_palms_and_sopes_banyan -- --nocapture
cargo build -p vegetation-tree-field-playground
MAYBRAID_CAPTURE_DIR=/tmp/grove-pilot \
MAYBRAID_CAPTURE_FILTER='pilot-*' \
MAYBRAID_SHADOWS=off \
  target/debug/vegetation-tree-field-playground
```

`MAYBRAID_CAPTURE_FILTER` also accepts comma-separated exact names, or a trailing
`*` prefix match. For example, `pilot-palm-close-*,pilot-jungle-close-*` captures
just the two required close comparisons. Keep captures outside the repository;
PNG files and transient logs are review artifacts rather than source files.

The capture app exits after saving its selected shots. PNGs are engine GPU
readbacks. Both arms use a **960 × 540** viewport/render resolution, scale factor
1, identical perspective cameras, fixed lighting and **shadows off**. The legacy
arm loads the real authored stick/ball/frond GLBs through `SceneRef` and the
production vegetation materials. It does not regrow Storybook replacements or
substitute cylinder/sphere preview meshes. The GPU arm consumes the authoritative
plant catalog. Orchard stays on the real legacy path in the mixed GPU shot.

The virtual animation clock is reset to zero and paused for every original pilot
shot, and GPU wind displacement is zero. Legacy shaders keep their static shader
deformation at the paused clock. GPU wood evaluates Hermite curves from authored
structural endpoints, radii and topology; the smooth surface intentionally
differs from the legacy bark GLBs. Broadleaf crowns retain the checked-in ball
kit geometry. GPU palms expand compact analytic rachis controls into fronds and
leaflets in the shader, rather than reproducing sampled legacy frond kits.

GPU shading reads the scene's actual directional and ambient light inputs. Its
surface response and LDR color treatment still differ from production materials.
The ordinary captures keep shadows off. The optional isolated shadow pair below
exercises Bevy directional shadow maps with PCF filtering. Point and spot-light
shadows are not supported by this custom path.

## Capture views and lifecycle

For each of `palm`, `jungle`, and `temperate`, the set contains paired
`pilot-<grove>-<view>-{legacy,gpu}.png` files:

| View | Camera / target |
| --- | --- |
| close | Framed from the actual first palm / Sope's Banyan / temperate plant descriptor bounds above ground; shared by both arms |
| edge | (50, 12, -35) → (50, 10, 50) |
| interior | (50, 2, 40) → (65, 10, 80) |
| mid | Exactly 460 m south of the catalog's minimum Z, centered on its X extent, looking at its above-ground center |
| far | Same formula, 650 m south of minimum Z |
| jungle structure | Sope root + (50, 25, 60) → root + (0, 60, 0) |

Edge/interior camera coordinates above are offsets from the individual fixture
tile origin. Mid/far use exact grown descriptor bounds so Jungle Massives' large
authored crown cannot leave a nominally distant camera inside its near band.
The close view excludes underground descenders from framing; those branches
remain in both representations and are occluded by the 4 km review ground. The GPU grove thresholds are 400 m (near → mid), 520 m (mid → far), and
1000 m (drop), using nearest-point bounds and hysteresis. The pilot far clip is
2000 m so the mid/far captures exercise actual detail transitions. The mixed camera is **(1515, 55, 1710) → (1700, 15, 1900)**.
`pilot-route-{admitted,retired,reentry}-{legacy,gpu}` performs an explicit fixture
admission, teardown, and re-admission at the same camera. These frames are intended
to expose catalog retirement/re-entry visually; they are **not** evidence of HCSG world traversal or
independent physics residency. Those behaviors require the wrapper tests and a
world route.

## Measurement boundaries

Each shot resets frame samples after scene replacement and waits for pending
GLB/merge roots and descriptor writes before its steady-state sample window.
Frame intervals use `Time<Real>` so slow software rendering is not silently
clamped to the virtual clock's 250 ms maximum. The `.stats.txt` files include
mean/p50/p95/p99/max frame interval, entity/mesh/body/collider counts, resident
descriptor counts, CPU Vec lengths/capacities, measured named tree GPU buffer
allocation (`Buffer::size`), descriptor bytes staged since shot setup, and CPU
catalog admission/encoding time. The retained per-view spans report visible
groves and branch/leaf candidates per detail band **before GPU compaction**.
These are exact submitted band candidates, not GPU readback of executed work.

The named GPU-buffer total covers tree descriptors and per-view buffers only;
it excludes templates, textures, transient staging/growth copies, driver
overhead, other vegetation, and legacy mesh buffers. Process RSS is recorded
separately, includes cache history, and is not equivalent to heap allocation or
GPU memory. Paired arms run in the same process, so retained arena/cache memory
must not be attributed entirely to the current shot.
Both arms create the same authored High, collision-policy-filtered per-tree
compound collider components. The isolated capture playground does **not** run
physics stepping or gameplay. These are matched visual/collider-allocation
fixtures, not a native gameplay performance benchmark. Report the actual adapter,
backend, build profile and software/hardware status with captured numbers. Do not
infer a native GPU speedup from llvmpipe captures or entity-count reduction.

The inventory records one-time recipe generation, authored extraction, collider
construction/spawn, and wrapper catalog-build times separately from frame
intervals. CPU descriptor Vec capacity and logical descriptor bytes are labeled
separately. These do not include allocator overhead, the original generated plant
objects, mesh caches, or all process memory. Native GPU execution timestamps, complete CPU/GPU allocation, and long-route
memory growth still need separate measurements. Do not mark
those acceptance criteria complete using these still-image stats.

## Wrapper and source boundary

The world switch is `MAYBRAID_EXPERIMENT_TREE_FIELD=gpu`; unset it for legacy.
Use `MAYBRAID_SHADOWS=off` for shadow-free comparisons. With directional shadows
enabled, explicitly select `MAYBRAID_CANOPY_SHADOWS=full` for custom tree casting,
or `MAYBRAID_CANOPY_SHADOWS=off` to disable canopy casting. The [current GPU renderer](../tree-field/README.md#sun-shadows)
uses fitted casters by default. The following limits describe the historical pilot. Only Palm Shade,
Jungle Massives and Temperate Lower Massives are eligible. Selected recipe
contributions in a blended HCSG grove share one catalog owner; nonselected
contributions retain their original presentation. High realizes the catalog,
retirement releases residency, and a rejected capacity check leaves the entire
selected contribution on legacy rendering with a diagnostic warning. It is not
reported as migrated.

World claims also wait for the render adapter's shared capability result. Pending
or unsupported devices retain legacy visuals; owners created while pending stay
legacy until their normal residency replacement. The readiness signal establishes
device support, not completion of asynchronous shader compilation.

The adapter consumes shared authored wood records and analytic palm controls
directly from the generated plants, plus High foliage IR for broadleaf crowns.
It never regrows a replacement from height/root sites. Stable plant IDs include
species, variant, varietal and placement. Shared wood records carry source branch
IDs, parent IDs, endpoints and radii from the original generated graph; render
buffer indices are not substituted for source ancestry. Hermite tangents are
derived from these structural relationships, while palm surface sampling happens
only on the GPU. This pilot exposes a structural source interface; independent
physics/destruction and the broader shared-skeleton work remain
[#1669](https://github.com/ramate-io/maybraid/issues/1669).

GPU capture metadata and collider extraction use `gpu_authored_plants`, including
inventory receipts. Palm fronds remain complete analytic controls; they are not
CPU-sampled into legacy foliage merely to count plants or construct trunk
colliders. Receipts record `source_foliage_nodes` and `analytic_frond_controls`
per plant. Those representation counts intentionally differ between arms and
must be excluded from source-composition equality checks. Compare actual species,
varietals, plant counts and placements instead. Camera framing for both paired
arms reads analytic catalog bounds without expanding palm fronds on the CPU.
Only the actual legacy arm asks for its sampled foliage presentation.

Physics-only per-tree producers reuse the legacy capsule conversion and budget.
They survive visual-child retirement and are removed with the streamed host.
GPU High residency can admit more distant colliders than legacy High/Medium;
independent actor-driven physics residency and destruction remain #1669 work.
No per-part legacy visual hierarchy remains on successfully migrated groves.

Folded palm blades use two triangles each. The shared foliage invocation template
now has 432/228/120 vertex slots for near/mid/far detail; broadleaf kits leave
unused slots degenerate. This costs additional vertex invocations for broadleaf
crowns and needs native profiling; lower descriptor memory does not establish a
rendering speedup. A separate palm draw bucket is a possible later optimization.


## Visual-upgrade review and deterministic wind

The original 40 `pilot-*` capture names and static settings remain available for
comparisons with earlier captures. A fresh executable uses the upgraded GPU
implementation for those names too; preserve source revision and binary hashes
with each evidence set rather than treating a reused filename as the old renderer.

The optional `upgrade-*` set adds matched legacy/GPU cameras for Waialea and Date
palms separately, Sope's Banyan crown and structural wood, an outer-canopy detail,
the mixed scene, and actual mid/far detail bands. Both arms share the review
lighting: warm-neutral key at 18,000 lux, cooler fill at 6,000 lux, ambient 320,
a muted green ground, and the same blue-gray background. Shadows remain off.
The GPU material is deliberately upgraded; lighting settings shared with the
legacy arm do not make the two material models identical.

The upgraded Sope structure camera sits 100 m south of the actual crown bounds,
25 m above the ground, looking at the trunk 40 m above its root. Its X offset is
20% of the crown width. This replaces the obstructed interior camera only for
`upgrade-jungle-structure-*`; the original pilot camera remains reproducible.
The separate close view frames the whole above-ground crown.
The upgraded mixed view frames the combined selected-grove bounds from above and
outside the crown, while the original fixed mixed camera remains available in
`pilot-mixed-*`. The nonmigrated Orchard remains within the fixture footprint.

```sh
MAYBRAID_CAPTURE_DIR=/tmp/grove-upgrade \
MAYBRAID_CAPTURE_FILTER='upgrade-*,wind-waialea-*,wind-jungle-*' \
MAYBRAID_SHADOWS=off \
  target/debug/vegetation-tree-field-playground
```

The two GPU wind series use four exact times: **0, 0.75, 1.5, 2.25 seconds**,
with strength **0.6 m**, speed **0.85**, and direction **(0.92, 0.38)**. The
Waialea camera frames a real crown; the Sope camera frames its outermost canopy
cluster so sub-metre motion remains visible on a very large tree. All four
frames keep the same camera and source catalog. Between these frames the fixture
retains the same GPU grove owners and collider entities; only the frozen time
input changes. Descriptor upload and catalog-admission receipts can therefore
show whether the renderer unnecessarily rebuilds content for wind.

The shader applies a coherent, species-weighted bend based on height above the
plant root, with the root pinned and displacement capped independently of source
scale. Palm leaflets add bounded tip flutter. Color and shadow vertices share
the structural deformation, so the shadow proof can test the same geometry.

These are frozen samples of the renderer's deterministic motion, not four newly
grown trees or a randomized pose sequence. The static upgraded comparisons keep
wind strength zero. Each `.stats.txt` records the review-lighting flag, wind time,
strength, and catalog reuse policy. Use the existing capture inventory alongside
it to verify source composition. Do not call an animated sequence verified until
its rendered frames have been inspected.


## Isolated shadow proof

The optional four-shot `shadow-palm-edge-*` set holds the authored palm fixture,
camera, lighting, and frozen wind constant. It records both legacy and GPU arms
with shadows **off**, then with the key directional light's real shadow maps
**on** and `CanopyShadowMode::Full`. The elevated camera includes the palm and
its surrounding ground so a cast shadow can be inspected directly. The fill
light never casts, and every subsequent ordinary shot resets the key and canopy
mode to off.

```sh
MAYBRAID_CAPTURE_DIR=/tmp/grove-shadow-proof \
MAYBRAID_CAPTURE_FILTER='shadow-palm-edge-*' \
  target/debug/vegetation-tree-field-playground
```

The default Bevy directional shadow-map allocation and normal/depth bias are
used. Per-shot `.stats.txt` and `.inventory.txt` receipts state
`directional_shadow_maps` and `canopy_shadow_mode`; the `on` names are a request,
not evidence that casting works. Review the actual on/off images and shader
errors before claiming support. Legacy materials retain their existing casting
policy (including noncasting wood where authored), so this is a capability
comparison rather than a promise of identical shadow silhouettes.

Following the isolated directional cast/receive proof, world admission accepts
explicit full/off canopy modes with directional shadows enabled. Default/proxy
still retains legacy presentation. The original 40 pilot shots, all `upgrade-*`
static comparisons, and wind sequences remain shadow-free. This is directional
PCF support only; it does not establish point/spot shadows or performance on a
native GPU.

## Larger grove patches

The opt-in `patch-*` fixtures grow **36 adjacent 100 m tiles**, covering a
**600 × 600 m** footprint per scene. These are distinct recipe evaluations at
original world coordinates, not copied plants, rescaled trees, or enlarged
single-tile screenshots. The enormous authored Jungle crowns may extend well
outside their generation footprint and overlap neighboring crowns.

| Patch | Tile-grid anchor (x, y, z) | Recipes |
| --- | --- | --- |
| palm | (0, 0, 0) | 36 Palm Shade tiles |
| temperate | (0, 0, 0) | 36 Temperate Lower Massives tiles |
| jungle | (1400, 0, 1600) | 36 Jungle Massives tiles |
| mixed | (1400, 0, 1600) | Four contiguous 300 m quadrants: 9 Jungle, 9 Palm, 9 Temperate, 9 legacy Orchard tiles |

The source inventory test records **116 palms**, **280 temperate trees**, and
**22 Jungle trees** (including four Sope's Banyans). The mixed patch contains
**119 selected trees plus 688 legacy Orchard plants**. These are actual grown
counts, not recipe possibilities; each capture records its own full inventory.

Each patch has `patch-<kind>-overall-gpu` and `patch-<kind>-edge-gpu` views.
The overall camera fits the actual combined above-ground crown bounds from an
elevated position using all eight corners, a 55° vertical FOV, 16:9 aspect ratio,
and 8% framing margin; the lower edge camera stands outside the nearest crown
boundary and looks into the grove. Both views retain the same generated catalog,
colliders, and any legacy Orchard entities. Bounds are cached after spawning,
so framing does not regenerate or sample the plants. Ground size, camera far
clip, and the preview-only drop distance grow with the actual bounds. Near/mid
thresholds are 400/1200 m; the drop distance is at least 4000 m. These settings
apply only to the patch review, not production residency or the original shots.

```sh
cargo test -p vegetation-tree-field-playground large_patch_sources_report_actual_inventory_and_bounds -- --nocapture
MAYBRAID_CAPTURE_DIR=/tmp/grove-large-patches \
MAYBRAID_CAPTURE_FILTER='patch-*' \
MAYBRAID_SHADOWS=off \
  target/debug/vegetation-tree-field-playground
```

Patch images use **1600 × 900** pixels and the existing upgraded review lighting.
They are explicitly **visual review, not benchmarks**: 24 initial warmup frames,
then 8 consecutive ready frames and no timing samples. Readiness checks actual
render-pipeline states, pending authored assets, descriptor writes, and the exact
expected selected-plant/catalog residency. The main nonshadow view must also
report at least one selection submission and no pending selection rebuild;
pipeline compilation alone does not prove indirect lists have been populated.
These submission counters are CPU encode receipts, not GPU execution readbacks.
Screenshot completion waits for GPU readback and a newly written file, so an old
PNG cannot satisfy the save gate. The original 72 pilot/upgrade/wind/shadow shots keep
their original 960 × 540 resolution and timing behavior.

Each inventory retains one row per actual tile plus every selected plant's
species, varietal and placement. Its `patch_summary` records all plant sites,
selected-species totals, expected GPU plant/catalog counts, exact crown bounds,
and draw distance. Orchard remains legacy and is included in the total site
count, not GPU residency. Stats add the actual camera/target, resolution,
readiness and `non_benchmark=true`; zero timing samples must not be interpreted
as zero rendering cost. The focused inventory test prints actual growth counts
and rejects duplicate tile origins, tiny populations and cameras inside the
crown boundary. Capture inspection remains necessary to judge the rendered grove.

## Painterly art-review stage

The optional `art-*` set replaces the neutral review stage with a procedural
meadow albedo, a vertex-colored gradient sky dome, warm directional sunlight,
cool ambient/fill light, and the camera's native `DistanceFog`. These are engine
materials and geometry; screenshots receive no image processing. No grass mesh
field, substitute trees, tree rescaling, or extra dependencies are introduced.
The very large authored Jungle canopies retain their source scale.

The eight `art-<palm|temperate|jungle|mixed>-<overall|edge>-gpu` shots share the
same patch scenes and bounds as their `patch-*` counterparts. The overall
views preserve the exact camera formula for comparisons at a fixed viewpoint.
Art edge views move to 20 m outside the crown boundary at 4.5 m eye height,
looking 120 m into the grove, so foreground trees occupy more of the frame.
The original plain patch edge cameras remain unchanged. Three further
shots, `art-waialea-close-gpu`, `art-date-close-gpu`, and `art-sope-close-gpu`, use
the existing authored-species close framing. Four additional canopy-review shots
are `art-oak-close-gpu`, `art-oak-underside-gpu`, `art-sope-underside-gpu`, and
`art-honu-close-gpu`. Oak and Honu close views fit all eight above-ground bounds
corners with 8% margin; the low underside views stay outside the actual crown
footprint and look upward into its lower silhouette. They select actual Braid
Oak, Sope's Banyan and Honu Banyan plants in the existing seeded recipes.
The focused `art-sope-fringe-gpu` view selects a real geometry-6 hanging accent
on Sope, places the camera outside the crown on its clearest outward side, and
fits the hanging span plus canopy context with an 8–55° lens. Missing Sope or
hanging geometry cancels the capture with an error; an ordinary foliage ball is
never substituted. The chosen leaf ID, lens and pose are recorded in inventory.

These five new canopy-review shots isolate the first actual matching generated
plant to prevent neighboring trees from hiding the subject. Its original pose,
scale, structure and canopy remain intact. Receipts explicitly report the source
grove count, one rendered plant, and omitted neighbors, plus the number and
length/width ranges of geometry-6 accents. This is individual-tree evidence;
the existing Sope close and all patch views still show their full source groves.

Two surface-inspection views extend that set: `art-oak-canopy-detail-gpu`
frames an actual outer, sun-facing oak foliage mass at 20° FOV from outside the
selected crown, and `art-sope-fringe-sunward-gpu` restricts accent/azimuth choice
to the existing key light's side. Both isolate the actual source tree and use
the unchanged art lighting; no special fill light is introduced. Existing
cameras, including the original shaded fringe view, remain reproducible. These
views support fixed-camera shader comparisons and do not guarantee that every
hanging leaflet escapes natural canopy shadow. Every visual-review receipt now
includes the actual camera world position, forward/up axes, FOV and far clip.

All eighteen are opt-in 1600 × 900
visual reviews with the short asset/pipeline/selection readiness gate and zero
benchmark samples, including the species close and underside shots. The existing
Sope close view and all 600 m patch camera formulas remain unchanged.

```sh
MAYBRAID_CAPTURE_DIR=/tmp/grove-art-review \
MAYBRAID_CAPTURE_FILTER='art-*' \
  target/debug/vegetation-tree-field-playground
```

The ground uses one generated 256 × 256 albedo wash mapped once over the whole
plane, with clamp sampling and quiet, nonperiodic green/ochre variation. It does
not tile across the stage. The sky is one low-detail
sphere centered on the camera, with a blue zenith and pale horizon. The key is
22,000 lux, the cool fill 4,500 lux, and ambient brightness 500. Linear fog starts
at `max(180 m, camera-target distance × 1.05)` and ends at
`max(2000 m, distance × 4.0)`, preserving nearby contrast while softening the far
stage. Fog color is sRGB `(0.76, 0.83, 0.84)` with directional glow disabled;
custom trees and standard-material ground/legacy foliage use the same camera fog.

Overviews keep shadows off to bound software-renderer cost. Edge and hero shots
request real full-canopy directional casting with two cascades out to 400 m;
very distant parts of giant canopies can lie beyond that shadow range. Receipts
record the exact stage/fog/light settings. The original materials, sky, fog and
cascade configuration are restored before subsequent ordinary comparison shots.
These controls describe the intended stage; inspect fresh runtime captures to
judge color, canopy readability, depth and actual shadow results.
