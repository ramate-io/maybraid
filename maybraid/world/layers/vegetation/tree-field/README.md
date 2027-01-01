# GPU-driven tree canopies

Working tree renderer: trunk, major limbs, a bounded branch skeleton, and a
layered foliage canopy generated on GPU from compact plant descriptors. Follows
the same requirements as
[#1637](https://github.com/ramate-io/maybraid/issues/1637) and
[#1638](https://github.com/ramate-io/maybraid/issues/1638), scaled up to trees.

Reuses the WESL library and grass/bush patch / select / indirect infrastructure.
Wood and foliage are distinct draw buckets. For world groves, Chico adapts
the authored skeletons and species colors in [its catalog](../chico/src/tree_field/authored.rs).
The playground also supports the procedural recipes in this crate.

## Integrated groves

Native worlds with a supported renderer use GPU fields by default. Use
`MAYBRAID_EXPERIMENT_TREE_FIELD=legacy` for the kit control. Headless tests
can opt into field ownership with `MAYBRAID_EXPERIMENT_TREE_FIELD=gpu`.
Each logical grove has one presentation owner. Unsupported adapters and
invalid source geometry keep the legacy presentation. The production catalog
covers 36 woody recipes (including the mixed understories) and five grass-only
recipes. [Ground cover](../grass-field/README.md) expands tufts from surface
sites. Only structural wood contributes tree colliders.

Enabled native owners lease compact tree silhouettes across the 1 km ring.
Each plant keeps its identity, root and color. One stem supports up to four
crown groups or eight analytic fronds. The same owner can replace that draw
with the complete authored tree. Two worker jobs at most expand detailed
groves within 165 m, nearest first. Moving beyond 205 m releases detail.
The compact range stays leased while upgraded. Full detail can only occupy
the first three quarters of each buffer, leaving address space for coverage.
When detail admission fails, the compact version stays active. A grove that
cannot fit even its compact version retries without drawing legacy kits.

The 90/260/1000 m tree bands set template detail. Projected-size pruning
also preserves the tallest connected wood path and the first crown anchor.
Collision continues to use the complete source sticks. See the
[native retest](../../../../../../profiling/grove-integration.md#residency-and-geometry-retest).

The palette starts from authored pigments. Overlapping clumps share broad
paint groups and gaps. Keep the center of a crown legible while allowing
openings around the rim. Below pixel scale the fine cutouts fade. Sope has
trailing willow curtains, Honu has leafy vines and palms expand curved fronds
from controls. The source scale of the massives is retained.

The [bark module](../shaders/src/wesl/bark.wesl) wraps the stem by interpolating
the unit circle. The distant band keeps broad stain and lichen. Near and mid
add pigment along resolved seams, fading between 35 and 95 m. Only close,
thick wood in the near bucket pays for parallax, fading between 6 and 19 m.
Relief changes the shading coordinates and leaves collision and depth intact.

See the [integrated review scenes](../tree-field-playground/PILOT.md) for
reproducible large patches and isolated bark views.

## Rigid motion

Submit `TreePoses::set` before `collect_catalog_ops` with the current owner’s
`GroveId` and the stable plant ID. A pose rotates about the authored root
and translates in world metres. The same transform follows wind deformation
for wood, leaves, fronds and their shadow geometry. Explicit retirement drops
the visual pose. Replay persistent state on the next admission. A detail
swap on the same owner preserves it automatically.

Each changed tree stages only the 32-byte tail of its GPU record. The render
snapshot counts these writes in `pose_upload_bytes_total`. Bounds are refit
for affected groves. Moved trees use the whole selected grove band, including
small branches and foliage normally pruned by projected size. This can draw
more detail but permits retained lists while the tree rotates. Switching
between rest, moved and destroyed states reselects affected views.

## Architecture

```text
CPU TreePatch (seed, storybook recipe, surface samples)
        │ Plant 96 B + pose 32 B / Branch 128 B / Leaf 128 B  (no per-branch ECS)
        ▼
persistent GPU storage
        │ compute select_wood  — frustum, LOD, topology-preserving prune
        │ compute select_foliage — reattach to major_parent when twigs drop
        │ compute finalize — six indirect argument records
        ▼
Opaque3d tubes + foliage coverage + visible foliage (three LODs each)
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
pendulous strands and leaves in the fragment shader. Color and detailed directional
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


## Camera foliage cost

Two immutable R8 textures (256 × 256 and 96³, 928 KiB of texels total)
store the brush and crown hash lattices for every view. The plane retains
the Hermite weights. The volume uses trilinear filtering with a contrast
correction, so the crown keeps similar coverage but individual openings
can move. Neither texture depends on a tree, camera or streamed patch.

Choose one camera path at launch with `MAYBRAID_FOLIAGE_PATH`.

| Value | Camera work |
| --- | --- |
| `reference` | Original procedural hash and cutouts in one draw per LOD |
| `single` | Filtered paint and cutouts in one draw per LOD |
| `fronds` | Shade foliage in one pass and submit straight fronds with four triangles per instance |
| `depth` | Write cutout depth for all LODs, then shade at equal depth |

Single-sample GPU cameras on Apple silicon Macs default to `fronds`.
Other single-sample cameras default to `depth`. Set the value explicitly
when reproducing older profiles. With `fronds`, wood still participates
in the shared depth prepass. Foliage writes depth during its color pass.

The straight frond kits use only the first 12 indices of the general
432, 228 or 120 index template. Selection packs these records from the
back of the input-sized range of each LOD list. Analytic palms and other
ordinary kits grow from the front. The camera reserves up to 65,536 extra
slots per list for broadleaf crowns. These draws reuse the crown index
buffer at full size, so coincident poles, rings and spray corners share
vertices. Any crown beyond the available space uses the ordinary draw.
Every input can contribute to at most one range.

Three indirect draws per specialized range use base vertex offsets to
address the same template. Wind, surface size and cutouts are unchanged.
With `MAYBRAID_TREE_AUDIT=1`, add `foliage`, `fronds` and `indexed` per
band to compare with `depth`. The separate `core` experiment reserves
the back range for broadleaf crowns instead.

The `depth` path adds three indirect draws within the same opaque item. It
reuses the selected lists, argument buffers and invariant vertex shader.
The first pass masks all color writes. The second uses read-only depth and
has no discard. Both pipelines must be ready before either draw runs.
Multisampled views keep single-pass alpha-to-coverage. Camera path selection
leaves shadow queues alone. Detailed shadow casters always use filtered paint.

For timings and draw isolation, see the [grove benchmark notes](../../../../../profiling/grove-fragments/README.md).

## Sun shadows

Set world shadows to Low or High in settings. For a reproducible launch use
`MAYBRAID_SHADOWS=high`. Off skips sun cascades. The separate
`MAYBRAID_CANOPY_SHADOWS` switch selects GPU tree casting independently of
the camera meshes, terrain and grass receivers.

| Canopy mode | Stem and branch casters | Foliage casters |
| --- | --- | --- |
| `proxy` (default), Low | Tapered strips | Fitted crowns in all cascades |
| `proxy`, High | Tapered strips | Cutout foliage in cascade zero, fitted crowns farther away |
| `full` | Wood templates | Foliage templates with cutouts throughout |
| `off` | None | None |

The High path uses the first cascade for detailed foliage when the atlas
resolution is at least 1024. In streamed groves this uses the middle template.
Both proxy modes use a padded light-space test that keeps upstream casters and rejects clumps outside
the cascade before expansion. Selection can be reused while translation
remains inside that padding. A rotated sun, a wider wind envelope or a changed
pass invalidates selection.

Each fitted caster uses four vertices and six indices. The crown shader
projects the authored axes into the light plane and breaks up the silhouette
with deterministic clumps. It fits palms to their spine and hanging sprays
to their downward reach. This adapts the fitted bounds idea from
[#1649](https://github.com/ramate-io/maybraid/pull/1649) without spawning
a parallel scene of caster meshes. Tree and ground-cover lighting share
Bevy directional maps. Ground cover never enters the shadow pass.
