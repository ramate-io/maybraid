# Vegetation shaders

Bevy materials (`leaf` / `frond` / `stick` / bump-out) plus a reusable **WESL
vegetation library** under [`src/wesl/`](src/wesl/).

## WESL library

Modules are embedded by [`VegetationWeslPlugin`](src/wesl.rs). Bevy import paths
are `vegetation_shaders::wesl::<stem>`:

| Module | Responsibility |
| --- | --- |
| `hash` | Stable plant IDs and nested density ranks |
| `canopy` | Shared regional macro openings, branching tuft density, and correlated paint groups; CPU reference in `canopy.rs` |
| `tuft` | Six unequal groups of three curved foliage lobes, with persistent LOD landmarks; CPU reference in `tuft.rs` |
| `foliage_mask` | Pure fine-leaf occupancy, hanging strands, dominant-axis projection, and stable paint noise |
| `bark` | Wrapped furrows, plates, rings, fluting, paper bark, pigment, lichen and optional five-layer parallax |
| `parting` | Root-pinned displacement for world, depth and raster grass interaction |
| `curve` | Rest curves, taper, `stable_frame`, `attachment_frame`, ribbons, woody tubes, teardrop leaves |
| `wind` | Root-anchored field + stiffness-aware deformation |
| `lod` | Projected height (actual render resolution), nested keep, buckets |
| `shading` | Painterly two-sided lighting, wood albedo, leaf wrap / crown gradient |
| `shadows` | Camera, directional cascades and distance fog shared by tree and grass colour passes via [`ShadowReceiverPlugin`](src/shadows.rs) at group 1 |
| `layout` | Compact Rust/WESL buffer contracts (grass). Bush descriptors live in `vegetation-bush-field`. |

Grass GPU entry points (and the [#1638](https://github.com/ramate-io/maybraid/issues/1638)
bush follow-up) must import these functions instead of copying them. Species
recipes stay outside this crate.

### Hierarchical canopy contract

`canopy_field(rest, seed, CanopyFieldParams(macro_scale, macro_gap, tuft_scale,
tuft_gap, edge_softness))` returns `density`, `macro_density`, `tuft_density`, and
`paint`, all in `[0,1]`. Length scales use the caller's regional coordinate units;
larger gap controls remove more coverage. `edge_softness` is a field-value width.
The CPU equivalent is `CanopyFieldParams::sample(rest, seed)`.

Supply the **same immutable regional frame and parent seed** to every overlapping
clump. XY spans the gap plane; Z is regional depth. Both density levels ignore Z,
so the raw field keeps front and rear openings aligned. This deliberate
extrusion is anisotropic: it does not promise identical openings from every
viewing direction. Choose the frame from the plant/region, never from the camera,
surface normal, clump ID, or wind-deformed position. On enormous trees, choose
scales that produce multiple canopy regions rather than one tree-sized gap.

The field uses three four-corner 2D noise evaluations: a bounded macro warp,
macro density, and variable-width tuft groups. Evaluate this shared density
before the finer nine-neighbor leaf mask. Map `paint` to palette groups rather
than adding independent speckle. All coverage thresholds and `discard` decisions
remain in the renderer; use the same inputs and policy for color and shadows.
The canopy module has no bindings, descriptors, camera/time inputs, or `discard`.

`canopy_supported_density(field_density, local_rest, inner_radius, outer_radius)`
retains foliage around an attachment area, fading back to the shared field toward
its boundary. It deliberately fills local interior gaps; only the raw regional
field has the depth-invariance contract above. Use immutable local coordinates
and identical support radii in the color and shadow passes. The tree renderer
uses radii `0.22/0.62`, with per-tree seeded outer porosity: macro thresholds
`0.16–0.32` and tuft thresholds `0.06–0.18`. This allows lush and open crowns
without cutting every attachment into disconnected islands.

### Tuft geometry and fine coverage

`tuft_vertex(seed, flattened, lod, index)` returns local `position`, smooth
`normal`, signed-width/root-to-tip `uv`, and `group_id` in `0..5`. All six groups
and their three lobes persist across LOD. Seeded child rolls present foliage
from ground level as well as from above. Broad fans overlap through a shared
interior; unequal tips retain an irregular edge without a closed core. Local positions fit `[-1,1]^3`; apply the caller's
affine pose and inverse-transpose normal transform afterward.

| LOD | Tuft vertices | Tree invocation budget |
| --- | ---: | ---: |
| Near (`0`) | 432 | 432 |
| Mid (`1`) | 216 | 228 |
| Far (`2`) | 108 | 120 |

Extra invocation slots return degenerate vertices. The CPU `tuft_vertex_count`
and `tuft_vertex` references verify bounds, finite normals, and persistent
landmarks. Projection tests cover central occupancy and connected coverage from
three axes at every LOD, while preserving openings around the outer edge.
Production expansion remains on the GPU.

`foliage_leaf_field(grid_position, seed, radii)` returns tapered-leaf occupancy
from a bounded 3×3 neighborhood. Radii are positive mask-grid units; existing
open/dense choices are `(0.43,0.58)` and `(0.54,0.68)`; the overlapping tuft renderer
uses `(0.65,0.82)` to retain crown volume around its structural gaps. Scale grid coordinates to
set physical leaf detail. `foliage_mask_plane` selects a dominant local-normal
projection; `foliage_noise3` and `foliage_hash13` supply stable paint variation.

`foliage_hanging_mask(uv, seed, HangingMaskParams(strands, rows_min, rows_max,
end_min, end_max))` returns hanging stem/leaf occupancy. UV is across `[-1,1]`,
down `[0,1]`; the existing curtain parameters are `(20,26,38,0.72,1)`. It returns
coverage only, so callers can combine it with structural density and apply their
own crisp cutoff. Neither fine mask uses screen-pixel dither or camera LOD.

Runnable composition check: [`src/wesl/import_smoke.wesl`](src/wesl/import_smoke.wesl).

```bash
nix develop --command cargo test -p vegetation-shaders --release --locked
```
