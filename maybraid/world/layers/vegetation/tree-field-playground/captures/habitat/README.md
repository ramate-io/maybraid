# Distant stands and forest floors in Discovery

Compare the [previous world captures](../painted-biomes/README.md). The forest
selection, four grove layers and shadow ranges carry over from those captures.

## What changed

- The playable horizon has a single stand draw per visible, populated proxy
  patch. The displaced terrain overlay remains available in standalone demos.
  A stand chooses a species from its nine samples and uses that species'
  dimensions, even beside a massive. Stand trees use approximate elevations
  and do not cast shadows.
- A 9 × 9 window of forest samples follows the viewer. The four climate
  weights now travel with four surface weights for braid grass, ferns,
  needles and leaf litter. Smooth interpolation across a forest face spans
  500 m on each side, with up to 96 m of displacement on each axis.
  The terrain evaluates the blend per pixel. Grass interpolates the four
  packed climate samples at its tile corners and keeps its existing
  nine-tile vote for species.
- Both shaders evaluate the same world-space color pattern. The terrain
  carries pigment beyond the last blades. Mineral strata stay exposed on
  steep faces. Near the viewer a single parallax march uses the blended
  surface profile. The effect fades between 35 and 50 m and can end sooner
  when details become subpixel.

## Replay

Follow the [Discovery setup](../horizon/README.md#replay). Use GPU vegetation,
Sharp, Low shadows and proxy canopy shadows. Pause the sky at noon. For the
orchard use `sky at 0.49`. The capture harness used software Vulkan, an 80 ms
spawn budget and a fixed 1/60 s simulation step with camera drawing suspended
during streaming. It restored normal time and drawing before the screenshots.
These images are for appearance review only.

The capture harness reloaded the final WESL from the working tree. The
orchard started at XZ (−8000, −1600) at 1024 × 576. The origin started at
(0, 0) at 800 × 450. Camera arguments are X, Y, Z, yaw and pitch.

| View | Camera command |
| --- | --- |
| [Valley](rose-valley.png) | `diagnostics camera -8000 -58 -1600 2.15 -0.61` |
| [Row](rose-row.png) | `diagnostics camera -8000 -63.8 -1600 2.63 -0.58` |
| [Hillside](rose-hillside.png) | `diagnostics camera -8000 -64.6 -1600 0.73 -0.24` |
| [Floor](rose-floor.png) | `diagnostics camera -8005.8477 -72.10 -1596.1775 2.62 -0.80` |
| [Path](rose-path.png) | `diagnostics camera -8024.34 -90.56 -1585.74 2.31 -0.31` |
| [East during streaming](origin-east-loading.png) and [east later](origin-east.png) | `diagnostics camera 0 420 0 -1.57 -0.26` |
| [North](origin-north.png) | `diagnostics camera 0 420 0 0 -0.26` |
| [High north](origin-high.png) | `diagnostics camera 0 1050 0 0 -0.51` |
| [South](origin-south.png) | `diagnostics camera 0 420 0 3.14 -0.26` |

## Remaining issues

The east screenshots finished at frames 400 and 657 of the same run. The
gap through the ridge closes as terrain arrives. Stands can still appear
before the corresponding surface. The north ridge also shows repeated
crown shapes, and the orchard path looks toward an abrupt vertical face.
The close floor has broad smooth patches where the material has little
grass coverage. A small, slope-aware stone trial could use those openings.
