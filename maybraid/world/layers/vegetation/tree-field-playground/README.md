# Tree-canopy playground

Deterministic viewer for GPU-driven BotW-like tree canopies stacked on
[#1641](https://github.com/ramate-io/maybraid/pull/1641) /
[#1643](https://github.com/ramate-io/maybraid/pull/1643).

```bash
nix develop --command cargo run -p vegetation-tree-field-playground --release --locked
```

WASD + mouse look (`L` toggles look). `/` opens commands. `F1` toggles the drawer.

## Commands

| Command | What it does |
| --- | --- |
| `spawn default\|close\|grove\|slope\|leafless\|sparse\|lod\|clear` | Patch ownership (not per-branch entities) |
| `camera orbit\|overhead\|underside\|ground` | Reproducible routes |
| `wind still\|gentle\|set --strength --speed` | Anchored travelling waves, stiffer wood |
| `lod host high\|medium\|low\|ultra-low` | Existing LOD host density scale |
| `shadows proxy\|full\|off` | Production default is proxy |
| `compare turf\|gpu\|kit on\|off` | Terrain mat vs GPU vs Storybook kit preview |

## Integrated review

Use the [large-patch fixtures](PILOT.md) for camera-matched reviews. This
short selection covers the meadow, a crown, hanging foliage, palm and jungle
edges and two wood-only material studies. For all integrated scenes use
`MAYBRAID_CAPTURE_FILTER='integrate-*'` and a fresh output directory.

```bash
MAYBRAID_TREE_DIAGNOSTICS=1 MAYBRAID_CAPTURE_DIR=/tmp/grove-review \
  MAYBRAID_CAPTURE_FILTER='integrate-groundcover-edge-gpu,art-oak-canopy-detail-gpu,art-sope-fringe-sunward-gpu,art-palm-edge-gpu,art-jungle-edge-gpu,integrate-oak-bark-gpu,integrate-sope-bark-gpu' \
  nix develop --command cargo run -p vegetation-tree-field-playground --release --locked
```

Each 1600 × 900 PNG has inventory and render statistics beside it. These shots
use frozen time. See the [native benchmark handoff](../../../../../profiling/grove-integration.md)
for timing.

## Grass populations

Run the 13 opt-in stills on a compute-capable adapter. For a single series use
a narrower filter such as `ecology-coral-*`.

```bash
MAYBRAID_CAPTURE_DIR=/tmp/ecology-review MAYBRAID_CAPTURE_FILTER='ecology-*' \
  nix develop --command cargo run -p vegetation-tree-field-playground --release --locked
```

Each study feeds a shared seed and overlapping neighbourhoods to nine
independent 100 m grass patches on flat ground. The meadow grades into tall
grass and monster grass. The other studies cover coral and meadow, tropical
tufts and ferns, and grass beneath eight scattered storybook trees.

| Shot suffix | What to inspect |
| --- | --- |
| `-habitat-gpu` | Overhead view of the same accepted sites with one colored mark per accepted site. The dark grid marks source tile boundaries. X increases right, Z down. Trees are hidden here. |
| `-overview-gpu` | Elevated view of the transition using the regular plant materials. |
| `-edge-gpu` | A 1.7 m eye height looking across the X = 100 m boundary from X = 96 m. |
| `-crossed-gpu` | Meadow only, continuing along the same line to X = 104 m. |

The 960 × 540 views use frozen wind and a 450 m review draw distance. The
overview uses full-density mid geometry and the map uses full-density cards.
Eye-level views retain the normal near and mid transitions. Each stats file
records the source habitats in row order and the reserved GPU candidate slots.
Some slots remain inactive. The playground does not read back accepted counts
or benchmark these shots.

## Captures

960×540 stills in [`captures/`](captures/). `kit-*` shots use the same camera as
the matching GPU shot, with GPU patches replaced by the existing Storybook Tree
ball-stick path. Grass from [#1641](https://github.com/ramate-io/maybraid/pull/1641)
is used as ground cover.

| File | View |
| --- | --- |
| `canopy-orbit.png` | Orbit around a close storybook tree |
| `kit-orbit.png` | Same camera, authored Storybook Tree kit |
| `canopy-overhead.png` | Crown silhouette from above |
| `canopy-underside.png` | Ground-level looking up into the canopy |
| `wood-leafless.png` | Branch skeleton without foliage |
| `canopy-close.png` | Layered canopy close-up |
| `kit-close.png` | Same camera, authored Storybook Tree kit |
| `grove-edge.png` | Small grove / forest edge |
| `slope-rake.png` | Trees following a slope normal |
| `lod-transition.png` | Near / mid / far in one view |
| `wind-gust.png` | Frozen travelling gust |

```bash
MAYBRAID_CAPTURE_DIR=maybraid/world/layers/vegetation/tree-field-playground/captures \
  nix develop --command cargo run -p vegetation-tree-field-playground --release --locked
```

Refresh these PNGs whenever the look changes.

## Honest measurements

Taken from the CPU-mirrored select path (same math as `select_wood.wesl` /
`select_foliage.wesl`) on a 36 m grove at 12 m spacing, 720p, 55° FOV.
**Not** a GPU timer capture — this environment has no M1-class Apple Silicon
sample.

Resident memory is `plants × 96 B + branches × 80 B + leaves × 64 B` plus six
LOD lists (`max_per_lod × 4 B`) and 120 B of indirect args per view.

CPU-mirrored 36 m grove at 12 m spacing, 720p, looking from ~22 m:

| | Count |
| --- | --- |
| Resident plants / branches / leaves | 9 / 216 / 4414 |
| Submitted wood / foliage instances | 199 / 3986 |
| Submitted triangles | 45 414 |
| Descriptor bytes | 300 640 |

Do not read triangle reduction as a raster-cost win by itself: far foliage
uses fewer leaves but larger size scale. Apple Silicon / M1-class GPU timers:
**not measured here**. Leaf count approaches `MAX_LEAVES_PER_PLANT` (512) per
tree; outer canopy shells are packed across every limb first so a clamp keeps
the crown.

## Species pilot

See [PILOT.md](PILOT.md) for the authored Palm Shade / Jungle Massives / Temperate Lower Massives fixtures, actual species inventories, matched GLB/GPU captures, and measurement limits.

The GPU world path supports [directional shadows](../tree-field/README.md#sun-shadows).
The default `proxy` mode uses fitted GPU casters. Select
`MAYBRAID_CANOPY_SHADOWS=full` for mesh casting or `off` to omit tree casters.
The isolated `shadow-palm-edge-*` captures compare casting off/on. Point and spot
shadow maps are outside this custom path's current support.
