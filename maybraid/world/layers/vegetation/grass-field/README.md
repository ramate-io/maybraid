# GPU-driven grass fields

Working field renderer for moderate-height grass plus the reusable WESL
vegetation library in [`vegetation-shaders`](../shaders/README.md). Tracks
[#1637](https://github.com/ramate-io/maybraid/issues/1637).

Terrain POM turf (~9.5 cm) remains the ground layer. Streamed groves generate
grass on the GPU. Sampled fields and the CPU selection fallback also use this
renderer. Grass creates no physics colliders.

## Architecture

```text
Terrain grid + habitat IDs ──► compute populate ──┐
Sampled patches ──► authored BladeDescriptor[] ───┴─► persistent GPU storage
                                                           │
  per view ◄───────────────────────────────────────────────┘
     ├─► compute select (frustum, nested density, LOD)
     ├─► compute finalize (draw_indexed_indirect)
     └─► Opaque3d procedural tuft and meadow ribbons
```

| Piece | Role |
| --- | --- |
| `GrassPatch` | CPU ownership. SDF/height samples, conservative AABB including tuft spread, wind and parting. |
| `GrassField` | Compact descriptor + patch-header snapshot. Generation bumps on change. |
| `GrassSelector` | CPU mirror of `select.wesl`. Tests drive this path end to end. |
| `select.wesl` | Per-view compaction into three LOD lists. Exact lane quotas prevent scheduling-dependent overflow. |
| `finalize.wesl` | Writes 20-byte `DrawIndexedIndirect` args. No CPU readback. |
| `blade.wesl` | Vertex-generated ribbons importing `curve` / `wind` / `shading` / `parting`. |
| `GrassPatchLod` | Thin adapter onto existing `LodSceneLevel`. UltraLow emits no blades. |

Grass receives directional shadows in the opaque phase. Ribbons and distant
ground strokes sample the same Bevy cascades as tree-field, using the first
shadowed sun and a cool skylight tint. Each surviving fragment needs one
filtered comparison, with a second only where cascades blend. Grass stays
out of shadow passes and runs selection only for 3D cameras.

Adapter fallback: `GpuDriven` when compute shaders exist, otherwise `CpuSelect`
(same math, `draw_indexed`). `Unsupported` is reserved.

## Measuring camera draws

Capture an unmasked baseline, then restart with
`MAYBRAID_SKIP_CAMERA_DRAWS=foliage` or a comma-separated combination of
`wood`, `foliage`, `grass` and `terrain`. Use the same camera, resolution,
shadow settings and warmup interval. In Metal captures compare `tree_wood`,
`tree_foliage`, `grass_blade` and `terrain/ground`. The vegetation switches
target GPU fields, while terrain covers Durham ground and its embedded turf,
including camera depth passes. Selection, population, mesh extraction,
pipeline specialization and shadow queues remain enabled. Removing a layer
can expose extra fragments in other draws, so timing differences need not add up.

For CPU attribution, compare the Tracy zones `grove grow skeletons` (cache
misses), `grove index skeletons` (physics source registration), and
`grove build compound` (collider creation). Report counts alongside totals
and match the actor populations before interpreting a CPU comparison.

Use [pipeline-profile](../../../../diagnostics/pipeline-profile/README.md)
in a separate run to check first-use variants. Compute and tree shadow
pipelines queue at render startup. Camera variants specialize with the actual
target format and MSAA sample count. Compare steady frames after those
variants are ready.

## Streamed populations

Chico looks up the producing forests of nine 100 m groves, including diagonals.
The input is independent of which neighbors have streamed in. Each tile and
layer supplies a seed shared with its neighbors, nine habitat IDs in +X then
+Z order, four packed ground weight vectors and a 33 × 33 elevation grid with shared
endpoints. Missing samples exclude the adjacent quads. With the header this
costs 4,436 bytes per admitted tile. The shared table in `population.rs`
supplies three recipes per habitat.

`populate.wesl` runs on admission or replacement. Each tile owns the roots in
its unwarped half-open footprint. The [ecology module](../shaders/src/wesl/ecology.wesl)
warps only the recipe lookup. Its displacement stays below half a tile, so the
four contributing centers always fit within the nine IDs. World-space noise
correlates nearby draws into colonies. Each accepted candidate keeps one whole
species, including its growth form and base palette. A uniform neighborhood
skips the categorical lookup. The GPU interpolates the four corner weights
for arid soil, meadow, understory and woodland once per accepted site. The
same forest layers guide the terrain material. World-space noise adds drifts
of jade and rose to the meadow palette.

Independent 40 × 40, 24 × 24 and 16 × 8 lattices provide primary growth,
low cover and accents. Each tile leases 2,304 descriptor slots (180 KiB).
Rejected sites have zero height. Counts refer to reserved candidates, since
selection and drawing require no readback. Native hosts prewarm grass inside
120 m and release it beyond 150 m, outside the 90 m draw limit. A denied
lease retries without switching the woody owner to legacy. Adapters using
CPU selection resolve the existing authored sites. A pending native adapter
caches the same compact source as a compute adapter. Admission waits for
device capabilities, so generation order cannot lock in CPU-authored tufts.

The primary and low layers share a rotated world-space growth field. Within
each accepted site the GPU distributes roots over the tangent plane with a
progressive sequence. Each LOD uses a prefix of the same roots. The first
four lanes keep separate, taller blades so a thinning bed still has a canopy.
Multipart flowers and reeds start after those lanes and share a stem within
each plant. Ferns and accents keep their individual clump shapes.

Single-segment cards have no intermediate vertices to show a curved crest.
The shader limits their droop and pins each base corner at its own rest
position, preserving width through wind and parting. By default the grove
card band keeps two or three upright blades per bed before the outer fade.
It thins them alongside the ground strokes over the last 18 m of the 90 m
range, or from the card transition if that comes later.

Coarse culling retains grove spans. Movement beyond 2 m refreshes per-site
bands inside those spans without repopulating grass. Accents and tall spears
use lower density ranks. At distance, one extra two-triangle ground stroke
per eligible bed site carries its color between the ribbons. The cutout
follows world-space noise across neighboring cards. This uses the card
list budget and fades before the drop distance. The shared tags and fade live
in `shaders/stand.wesl`. See the [review fixtures](../tree-field-playground/README.md#grass-populations).

## Sampled tufts

```rust,ignore
let patch = GrassPatch::from_oriented_height_sites(seed, sites)
    .with_species(GrassSpecies::tropical())
    .with_gpu_tufts()
    .with_grove_residency();
```

Each site supplies `(world_root, surface_normal, authored_height_m)`. The CPU
stores and uploads one 80-byte descriptor per site on catalog admission, with
no CPU blade expansion or per-frame descriptor regeneration. `palette.w < 0`
marks a tuft and stores its spread radius; sampled blades retain their original
nonnegative value. The GPU select pass packs the site index and blade lane into
the instance list. Vertex expansion derives stable facing, position, height,
width, bend and color from the site seed and lane. Roots follow the site plane.

Ordinary tufts have 8 / 4 / 2 nested blades in the near / mid / card bands.
`with_ground_cover(radius_m)` turns sparse sites into wider meadow patches
with 64 / 16 / 4 lanes. Common Tufts use a 2.4 m disk and Wild Grass uses
1.65 m on the sampled path. Steep slopes narrow the footprint. The disk edge
is shorter and cooler.
The bend sign in `shape.x` selects meadow expansion. A tagged instance index
reserves six low bits for a stable blade lane and 25 bits for the site.
Sampled groves use retained patch spans. Standalone fields use per-site
distance and projected height. Both also apply site-density rules. Species
recipes include `meadow`, `shade`, `dry`, `marsh`, `alpine`, `fern` and `tropical`.
Authored site heights override recipe height. Tropical undergrowth uses a
broad fern ribbon with paired cuts along the central stem. The sign of
`shape.y` flags this profile. Cuts close as their pitch approaches one pixel
and only the near band evaluates them. Wind, root darkening and subtle backlight
are evaluated per generated ribbon. `with_gpu_tufts()` is opt-in: existing
sampled patches still emit one ribbon per descriptor.

`max_blades` limits admitted descriptors/sites per rebuilt field.
`max_per_lod` limits actual ribbon instances in each view's LOD list. Before
compaction, capacity is divided among logical candidate sites in lane-major
order: every candidate receives its first lane before any receives its second.
The remainder goes to the first candidate ordinals in the retained span list.
CPU and GPU use the same ordinals, including sparse arena offsets. Consequently
capacity never depends on GPU invocation order. Culled/density-rejected sites
and lanes absent at coarse LOD can leave unused reservations; no extra packing
pass recovers them. Counts are bounded by the same cap even when all sites are
near. GPU list allocation allows up to 64 lanes per site (rounded
by the shared allocator); the uniform enforces the configured cap exactly.
Resident “blade” counters count descriptors/sites; submitted counts and indirect
arguments count expanded ribbon instances.

## Parting

`GrassFieldSettings::parting` controls visual deformation; it adds no collision
shapes. `World` (default) samples tagged `GrassPartingOccluder` capsules. `Depth`
uses a camera depth prepass for opaque geometry; `Raster` uploads a bounded
world-XZ occupancy mask from tagged occluders; `Off` disables the effect.
Strength, influence radius, depth falloff and camera-distance cutoff are
configurable. Roots remain anchored; parting operates after wind so the rest
curve is not evaluated twice. Tuft bounds include spread and maximum parting
for each site's authored height. Attach `GrassPartingOccluder` to actors or
props that should bend grass; world mode does not require per-blade CPU work.

## WESL modules (reusable, including [#1638](https://github.com/ramate-io/maybraid/issues/1638))

Imported as `vegetation_shaders::wesl::<stem>`:

| Module | Grass | Bush follow-up |
| --- | --- | --- |
| `hash` | plant id, density rank | same |
| `curve` | rest curve, ribbon, `stable_frame` | `attachment_frame` at branch `t` |
| `wind` | stiffness ≈ 0 | higher stiffness for wood |
| `lod` | projected height at actual resolution | same budgets |
| `shading` | painterly wrap + root darkening | wood/foliage palettes |
| `layout` | `BladeDescriptor`, view uniform, indirect | extra branch fields in the bush crate |
| `parting` | view-dependent tip swath (world default; depth / raster settings) | bushes reuse the same envelope |

Do not copy these functions into grass/bush entry points.

## Playground

```bash
nix develop --command cargo run -p vegetation-grass-field-playground --release --locked
```

In-game `/` commands: `spawn meadow|clump|slope|crest`, `camera orbit|overhead|ground`,
`wind still|gentle|set`, `lod host high|medium|low|ultra-low`, `shadows proxy|full|off`,
`compare turf on|off`, `spawn parting`, `parting off|depth|raster|world`,
`parting set --stamp-scale`.

Captures (BotW meadow lighting):

```bash
MAYBRAID_CAPTURE_DIR=maybraid/world/layers/vegetation/grass-field-playground/captures \
  nix develop --command cargo run -p vegetation-grass-field-playground --release --locked
```

See the [playground README](../grass-field-playground/README.md).

## Tests

```bash
PRE_COMMIT_DISABLE=true nix develop --command cargo test -p vegetation-shaders --release --locked
PRE_COMMIT_DISABLE=true nix develop --command cargo test -p vegetation-grass-field --release --locked
PRE_COMMIT_DISABLE=true nix develop --command cargo test -p vegetation-grass-field-playground --release --locked
```
