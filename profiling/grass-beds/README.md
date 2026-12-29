# Grass startup and opaque shading at `dc6de957a`

This page records the earlier experiment. See [the current review](../grove-flow/README.md) for the new depth default, controls and grass beds.

Stacked on the [world opaque probe](../world-opaque/README.md). Keep the
default retained renderer, split foliage depth, fog and Low proxy shadows.
Shared camera depth remains opt-in.

## Native check

1. Cold-start the Area 1746 forest three times at the same camera and sun.
   Use `MAYBRAID_GRASS_AUDIT=draw` and `MAYBRAID_TREE_DIAGNOSTICS=1` outside
   scored runs. Wait for the final view and inventory. Compare `selection`,
   `spans`, `sites`, `population_sites`, `authored_sites`, indirect counts and
   overflow. On the original four-span view expect 9,216 population slots
   and zero authored sites. Other views can select a different number of
   spans. The count covers reserved candidates, including rejected sites.
   If it differs, keep the log and compare `grove catalogs` by tile and layer.
   Use `MAYBRAID_GRASS_AUDIT=1` only for a follow-up counting live sites.
2. With diagnostics off, compare the same forest pose at
   [156f220f1](https://github.com/ramate-io/maybraid/commit/156f220f1b5630d3628d1976e2faec9183706cf5)
   and this default, then toggle only `MAYBRAID_WORLD_RENDER=tree-depth`
   on this revision. Check the log for **tree depth encoded in camera
   prepass**. Inspect the canopy against bright ground, high-contrast
   terrain edges, ground cover and a slow camera turn. Reject regressions
   even when timings improve.
3. Record total GPU busy, opaque vertex and fragment, prepass and shadows
   at fullscreen 1080p Sharp, Low shadows, VSync off. Repeat the default pair
   on exposed cracked ground if the change is hard to isolate. Keep
   camera height and pitch fixed. Only repeat a walk for a visual pass.

## Scope and local checks

A pending native adapter retains the procedural source. CPU selection still
uses authored grass. The old 5,191-site launch is consistent with mixed
sources, but its aggregate count cannot establish the cause. Generation
and device admission now make separate decisions.

The grass sites share a growth pattern across both bed layers. Height,
color and facing no longer describe a radial mound at each site. The
same 2,304 slots per population and 64/16/4 maximum lanes per bed remain.
Actual submitted counts can change with habitat and camera position.

Shared depth uses the foreground side of the reverse-Z terrain edge
filter. It also affects terrain edges against other nearer geometry.
The default keeps the original symmetric filter.

The near crack shader visits four cells instead of nine where the jitter
bound guarantees the same clamped height. It skips normal taps on proven
plateaus. Wide distant cracks retain nine cells. A software Vulkan compute
check compared 1,048,576 positions across positive and negative coordinates
out to 100 km. All heights matched the full search. All 864,707 skipped
normal evaluations had four flat taps. A separate 1,048,576-root probe found
no violations of the spread radius or tangent plane (tolerance 0.00001 m).
These are correctness checks. Native timings remain open.

## Forest comparisons

Left shows 156f220f1 with shared depth. Right shows the grass and edge
changes with shared depth. Each pair has the same recorded camera position
and rotation. Both settled inventories contain 64,264 plants, 127,326 branches
and 165,953 leaves with zero truncation. The grass changes distribute growth
into irregular beds with more bare soil beneath part of the canopy.

- [Ground-level blades](noon-grass.jpg)
- [Crowns against the cliff](noon-crowns.jpg)
- [Under the canopy](noon-settled.jpg)

On the initial six-span selection, both runs supplied 13,824 slots with
zero overflow. The new audit split those into 13,824 population slots and
zero authored sites. The near/middle/card indirect counts changed from
40,936 / 4,920 / 2,387 to 50,024 / 4,760 / 1,994. Check the added near
work on hardware. These counts describe the starting view before moving
the camera to the three review positions.

As a local fringe check, the upper crown region of the 800 × 450 image
(x 100–509, y 120–209) had 1,067 pixels more than 32 luma levels darker
than the original default without shared depth. With the one-sided filter
that fell to 254. This includes motion and shading differences. Inspect in
motion at native resolution before promoting shared depth.

These are software Vulkan game captures with the same local warmup harness
as the parent. It suspends cameras during streaming, uses a fixed clock and
raises the spawn budget during warmup. The harness is outside the game
source. The captures predate the terrain arithmetic optimization and the
final CPU-only adapter shortcut. No software frame times are used.
