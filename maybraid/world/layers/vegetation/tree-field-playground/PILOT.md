# Species-preserving grove pilot (#1670)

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

The virtual animation clock is reset to zero and paused for every pilot shot and GPU wind displacement is
zero. Legacy shaders keep their static shader deformation at the paused clock;
that material difference must be considered in visual review. GPU wood uses
procedural tubes instead of the authored bark mesh surface. Foliage/fronds use
the checked-in kit geometry and palette, while the custom draw path still has
different lighting/fog/tone mapping from the production material path. Shadows are not
supported by this experimental GPU path, so these captures make no shadow-parity
claim.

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
admission, teardown, and re-admission at the same camera. This verifies catalog
retirement/re-entry visually; it is **not** evidence of HCSG world traversal or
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

The world switch remains `MAYBRAID_EXPERIMENT_TREE_FIELD=gpu` with
`MAYBRAID_SHADOWS=off`; unset the first variable for legacy. Only Palm Shade,
Jungle Massives and Temperate Lower Massives are eligible. Selected recipe
contributions in a blended HCSG grove share one catalog owner; nonselected
contributions retain their original presentation. High realizes the catalog,
retirement releases residency, and a rejected capacity check leaves the entire
selected contribution on legacy rendering with a diagnostic warning. It is not
reported as migrated.

The adapter consumes the existing generated High plant IR. It never regrows a
replacement from height/root sites. Stable plant IDs include species, variant,
varietal and placement; branches and foliage are catalog records. The current
High IR exposes structural segment geometry but not original SBS parent topology:
segments remain independent authoritative world-space records. The future shared
skeleton interface in #1669 must add original parent/attachment metadata rather
than interpreting these rendering attachment indices as authoritative ancestry.

Physics-only per-tree producers reuse the legacy capsule conversion and budget.
They survive visual-child retirement and are removed with the streamed host.
GPU High residency can admit more distant colliders than legacy High/Medium;
independent actor-driven physics residency and destruction remain #1669 work.
No per-part legacy visual hierarchy remains on successfully migrated groves.
