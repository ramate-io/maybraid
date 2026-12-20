# Painted biomes in Discovery

The grove recipes, four forest layers and world selection are unchanged.
Compare these views with [Crown scale](../crown-scale/README.md).

## What to look for

* Broadleaf crowns have a persistent center and asymmetric sprays. The
  projected-size thresholds and the 384, 156 and 120 vertex budgets carry
  over. Compare Crowns with the same grove from further back.
* The sun casts broader near canopy shadows. Low reaches 360 m and High
  reaches 640 m. The outer cascades cover more terrain with the same map
  sizes, so distant shadows are coarser and more casters may be visible.
* Beyond the individual groves, the terrain overlay carries low growth.
  The tallest woody layers gain folded silhouettes. Their terrain patches
  share one indexed mesh of 144 possible sites. Each patch supplies 36
  elevations and the neighborhood profile. The shader chooses broadleaf
  or conifer shapes and a subset of sites at larger cell sizes. This is
  an approximation. Density and root elevation can change between rings.
  These silhouettes have no physics or shadow draws.
* The selected forest layers tint the terrain using a moving 9 × 9 grid
  of forest cells. A grass tile gets four packed corner samples at admission.
  This leaves the separate nine-tile habitat vote in place. Look for cool
  woodland soil, dry mineral slopes and pink bands of braid grass.

## Replaying the views

Follow the [Discovery setup](../horizon/README.md#replay). Use GPU vegetation,
Sharp and proxy canopy shadows. Pause the sky at noon before moving the free
camera. The capture build used software Vulkan, allowed 80 ms for scene
spawns, paused camera drawing during streaming and reloaded shaders. The PNGs
are for visual review. They carry no frame timing claims.

| Start XZ | Resolution | Shadows | Sky |
| --- | --- | --- | --- |
| 1746.8, 1037.9 | 960 × 540 | High | Noon, then `sky at 0.529` |
| 0, 0 | 800 × 450 | Low | Noon |
| −8000, −1600 | 1024 × 576 | Low | `sky at 0.49` |

## Review notes

The east-facing vista at the origin gained terrain between frames 265 and
550 at the same camera pose. The north view still shows hard transitions
between some patches. In Area 1746 a steep terrain wall and trees without
visible ground remain behind the village, including in the later captures.
The grass color also ends sooner than the orchard canopy.

The orchard session triggered a duplicate grove owner assertion at the end
of the run. These images precede the retirement fix. A separate test on
software Vulkan verified the tree and grass catalog handoff on retirement.

## Cameras

| View | Free camera command |
| --- | --- |
| [rose-row.png](rose-row.png) | `diagnostics camera -8000 -63.8 -1600 2.63 -0.58` |
| [rose-valley.png](rose-valley.png) | `diagnostics camera -8000 -58 -1600 2.15 -0.61` |
| [rose-path.png](rose-path.png) | `diagnostics camera -8024.34 -90.56 -1585.74 2.31 -0.31` |
| [rose-hillside.png](rose-hillside.png) | `diagnostics camera -8000 -64.6 -1600 0.73 -0.24` |
| [forest-crowns.png](forest-crowns.png) | `diagnostics camera 1782 -325 1030 3.12 -0.31` |
| [forest-canopy.png](forest-canopy.png) | `diagnostics camera 1799 -327 1088 0.55 -0.62` |
| [forest-beyond.png](forest-beyond.png) | `diagnostics camera 1778 -269 853 3.12 -0.31` |
| [origin-east.png](origin-east.png) | `diagnostics camera 0 420 0 -1.57 -0.26` |
| [origin-south.png](origin-south.png) | `diagnostics camera 0 420 0 3.14 -0.26` |
| [origin-high-north.png](origin-high-north.png) | `diagnostics camera 0 1050 0 0 -0.51` |
| [origin-east-early.png](origin-east-early.png) | `diagnostics camera 0 420 0 -1.57 -0.26` |
