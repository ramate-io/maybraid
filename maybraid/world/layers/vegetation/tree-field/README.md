# GPU-driven tree canopies

Working tree renderer: trunk, major limbs, a bounded branch skeleton, and a
layered foliage canopy generated on GPU from compact plant descriptors. Follows
the same requirements as
[#1637](https://github.com/ramate-io/maybraid/issues/1637) and
[#1638](https://github.com/ramate-io/maybraid/issues/1638), scaled up to trees.

Reuses the WESL library and grass/bush patch / select / indirect infrastructure.
Wood and foliage are distinct draw buckets. Tree recipes stay in this crate.

## Architecture

```text
CPU TreePatch (seed, storybook recipe, surface samples)
        │ compact Plant 96 B / Branch 80 B / Leaf 64 B  (no per-branch ECS)
        ▼
persistent GPU storage
        │ compute select_wood  — frustum, LOD, topology-preserving prune
        │ compute select_foliage — reattach to major_parent when twigs drop
        │ compute finalize — draw_indexed_indirect × 6
        ▼
Opaque3d tubes (near/mid/far) + layered canopy cards
```

| Piece | Role |
| --- | --- |
| `TreeRecipe::from_storybook` | Thin adapter onto Temperate Lower Massives storybook ranges |
| `TreePatch` / `TreeField` | CPU ownership and persistent descriptor buffers |
| `TreeSelector` | CPU mirror of `select_wood.wesl` / `select_foliage.wesl` |
| `wood.wesl` / `foliage.wesl` | Vertex-generated tubes and layered leaves importing shared WESL |

Far LOD keeps trunk + major limbs plus aggregated canopy cards so the crown
silhouette and height remain. `LodThresholds::tree_default()` is farther than
bush card distance.

## Tests

```bash
PRE_COMMIT_DISABLE=true nix develop --command cargo test -p vegetation-shaders --release --locked
PRE_COMMIT_DISABLE=true nix develop --command cargo test -p vegetation-tree-field --release --locked
PRE_COMMIT_DISABLE=true nix develop --command cargo test -p vegetation-tree-field-playground --release --locked
```

## Playground

```bash
nix develop --command cargo run -p vegetation-tree-field-playground --release --locked
```

Captures:

```bash
MAYBRAID_CAPTURE_DIR=maybraid/world/layers/vegetation/tree-field-playground/captures \
  nix develop --command cargo run -p vegetation-tree-field-playground --release --locked
```

## Painterly grove direction

The grove art pass builds on the species pilot. Massive jungle trees retain the
original authored height distribution, including trees over 200 m; their scale
is intentional. Grove-specific source profiles organize leaders, taper and
layered crown masses while preserving species, placement and shared collision
sources.

Authored broadleaf clumps combine two unequal, elongated closed cores with folded
outer sprays. Both now use real fragment cutouts: irregular small-leaf coverage
opens holes through the surface and breaks its silhouette. Leaf detail scales
with the authored affine size so massive crowns do not grow enormous cutout
leaves. Overlapping cores
keep the crown full without making its outer layers opaque. Both cores and five dominant sprays persist across detail
bands; nearby views add shorter interior sprays within the same silhouette.
Projected clump size promotes detail within the existing 432/228/120 vertex
budgets. Broad paint patches group warm yellow-green highlights against cooler
blue-green interiors, with leaf-shaped surface variation. Selective, gravity-curved hanging foliage borrows
from willow forms for Sope and Honu banyans; oak remains a non-weeping contrast.
These decorative accents expand into three gravity-curved ribbons, cut into fine
pendulous strands and leaves in the fragment shader. Both color and directional
shadow passes evaluate the same stable local cutout; no screen-pixel random
dither is used for authored foliage. Compact anchors and parameters remain on
the CPU, with no foliage colliders or CPU-expanded surface meshes. Screen-size detail
selection also covers hanging sprays, including zoomed views, and stronger
ambient foliage lighting keeps shaded layers readable under massive crowns.
Palm fronds remain
analytic GPU foliage with broader, swept and tapered leaflets. Bark uses quiet
filtered strokes and palm scars instead of high-frequency striping.

These are original procedural assets inspired by the broad shapes and painterly
lighting of Breath of the Wild. The production tree renderer uses scene lights,
directional shadow maps and native camera fog; the art-review playground adds a
meadow stage to evaluate the trees together. Capture commands and limitations
live in the playground's `PILOT.md`.
