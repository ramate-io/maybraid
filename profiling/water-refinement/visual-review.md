# Programmable water: visual review

The new close-reference clip demonstrates actual swell geometry: a stationary capsule's exposed orange height varies from **10–64px**, versus **43px throughout** with displacement disabled. Separate controls show contact ripples decaying back to still water and turquoise current streaks on a flat surface. Foam now forms finite curved patches on steep surfaces; it remains bold at the deliberately strong diagnostic wave setting.

[Play the 8-second geometry ON/OFF comparison](evidence/programmable-swell-comparison.mp4) · [Contact-only clip, 5 seconds](evidence/contact-only.mp4) · [Current-only clip, 3 seconds](evidence/current-only.mp4)

## Swells and steep-surface foam

![Matched phases: geometry ON left, OFF right](evidence/programmable-swell-sheet.png)

The authored swell is `--swell 0 1 1.2 32 6 0`: +Z direction, nominal amplitude 1.2m, wavelength 32m, speed 6m/s and phase 0. This is a strong demonstration setting, not default beauty. The fixed capsule is 12m ahead of the camera; it does not float or simulate buoyancy. Both runs emit zero contact events.

The geometry toggle also gates wave-derived normals and foam. Thus these are **matched camera/phase** captures, not a normals-held-fixed comparison. The changing marker waterline supplies the geometric evidence; shading differences alone would not. The nominal amplitude is modified by mesh-pitch filtering and the shore envelope. [Measurement method, settings and historical comparison](vertex-wave-motion.md).

The final foam replaces the intermediate solid ribbon with finite curved patches. Near-camera patches still occupy a large image area under this authored wave. This open-water scene confirms foam away from shore, but does not measure shore amplification quantitatively. The shallow trough cap and shore-peaking envelope also have numerical coverage described in [the design notes](design.md).

## Default style

![Default swells at the original grazing camera](evidence/default-swells-grazing.png)

This separate still uses the default swell collection, wind 1, flow 0 and no actor at time 2s. It is more restrained than the marker diagnostic. The finite terrain patch, broad wave shapes, analytic sky/sun reflection and visibly stylized foam remain limitations; this is not a scene-object reflection demonstration.

## Contact-only ripples

![Before contact, first contact, trail and decay](evidence/contact-only-sheet.png)

With all swells, flow, current and current lines disabled, the capsule moves 6m and descends 1.8m over 20 authored frames, then stops. Telemetry records **4 cumulative emissions**, **0 drops**, peak **4 active** events and **0 active/history entries** by frame 74. The first recorded event is `Step`, followed by `Wake` records; this evidence does not claim an `Impact` classification. The trail is visible at frame 20 and absent at the final frame. [Telemetry](evidence/contact-only-interaction-stats.txt) · [Settings](evidence/contact-only-settings.txt).

## Programmable current lines

![Current streaks at time 0 and 1.467s](evidence/current-only-sheet.png)

The overhead control uses `--wind 0 --swell 0 1 0 32 6 0 --flow 1 --current 1 0 --current-lines 1`: flat water with a +X current of 1m/s, no actor and zero contact events. Turquoise streaks are visible without white steepness foam. Their motion is subtle in this three-second view; the crossfaded pattern nearly returns to its starting appearance at the end. This is a visual current signal, not transported fluid simulation.

The field has calm gaps. An initial small overhead view landed in one and showed no lines even after correcting its flow multiplier; it is excluded from the evidence. The final wider view is centered on a nearby nonzero part of the same field. [Settings](evidence/current-only-settings.txt) · [Telemetry](evidence/current-only-interaction-stats.txt).

## Method and provenance

All new captures use seed 42, shared 160m terrain/water cells, radius 2, res2=5 (nominal 5m mesh pitch), 640×360 and 15 authored frames per second. Playback has no speedup. The paired video adds labels above unchanged render pixels. Only selected sheets, compressed clips, settings and bounded telemetry are included; raw sequences remain under `/workspace/scratch/refinement/water5-*` and `water4-reference-off`.

| Scene | Camera XYZ | Target XYZ | Time / duration |
|---|---|---|---|
| Fixed marker | `(14743,-346.76165,26600)` | `(14743,-348.3,26612)` | 0s / 120 frames, 8s |
| Default grazing | `(14743,-346.7,26600)` | `(14743,-348.56,26800)` | 2s / still |
| Contact only | marker camera | marker target | 2s / 75 frames, 5s |
| Current only | `(14736,-298.56,26656)` | `(14736,-348.56,26656.01)` | 0s / 45 frames, 3s |

The marker's resting water surface is -348.56165m and local clearance is approximately 11.23m. Its scene has 34 meshes and 199,400 vertices including the marker. Adjacent settings and scene diagnostics contain full commands and sampled bounds. Capture waits for stable positive terrain mesh counts; this is a settling heuristic, not proof of complete streaming.

The final source is the programmable-water change containing this report, based on the first presentation iteration `f81543b23`. The saved `durham-water-5` binary includes the shallow trough cap and final foam patch shape. The OFF control uses `durham-water-4`: the later difference is foam shape only, and the flat OFF surface has no steepness foam. Geometry, optics, camera and phase are unchanged.

| Executable | SHA-256 |
|---|---|
| `durham-water-5` | `5612659bed3aaf7d85ee800b4b250e62e297741256f0bc1ec26d4326c0f1b710` |
| `durham-water-4` (OFF only) | `54b4fcdf906d4a8b7edb58816a50c30d318073dd62d82b80c11e8319101baff2` |

The new water layout v3 was first run against the existing baseline cache, then reused for warm captures. Water remained visible and displaced on reload; there were no missing-attribute/shader errors in the capture logs. This exercises migration/reload in addition to the automated cache tests, rather than relying solely on a fresh directory.

The [published PR1699 presentation review](presentation-1699.md) is historical: its optics comparisons and claims about unchanged vertex geometry refer only to that first iteration. The [long-swell clip](vertex-wave-motion.md#historical-check-published-pr1699) honestly records the earlier wave's weak geometric visibility.

Rendering used Vulkan llvmpipe LLVM19 under Xvfb77. Authored 15fps playback is not measured renderer throughput; these captures support no hardware-performance claim. They do not establish moving-camera LOD continuity, arbitrary current-bend behavior or multi-seed water coverage.
