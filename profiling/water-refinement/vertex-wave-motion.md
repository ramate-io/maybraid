# Programmable vertex-wave motion

[Play the 8-second matched geometry comparison](evidence/programmable-swell-comparison.mp4)

A fixed capsule 12m ahead provides a close waterline reference. With displacement enabled, the exposed orange marker height varies from **10–64px**; with displacement disabled it stays **43px**. The capsule does not move, float or simulate buoyancy. Both runs emit zero contact events, so the change is not a contact ripple.

![Geometry ON left, OFF right at matched phases](evidence/programmable-swell-sheet.png)

This is an explicitly authored, strong swell: `--swell 0 1 1.2 32 6 0` (direction +Z, nominal amplitude 1.2m, wavelength 32m, speed 6m/s, phase 0). It is not the default beauty setting. Mesh-pitch filtering and the shore envelope modify actual amplitude; the screenshot measurement is not a metre-scale amplitude estimate. Near-camera foam patches remain conspicuously large in this diagnostic.

Both sides use seed 42, camera `(14743,-346.76165,26600)`, target/marker center `(14743,-348.3,26612)`, 160m cells, radius 2, res2=5 (5m nominal pitch), zero current/flow, and time 0.000–7.933s. The rest surface is -348.56165m and marker clearance is approximately 11.23m. There are 34 meshes/199,400 vertices including the marker. The clip contains 120 frames at 15fps: eight seconds at real authored speed, without time scaling. Labels add 30px above the untouched 640×360 captures.

`--geometry` also gates wave-derived normals and foam. Thus the comparison is **matched camera/phase**, not normals held fixed. Shading changes alone would be insufficient; the marker occlusion/waterline supplies the geometric evidence. ON uses the final `durham-water-5` foam shader; OFF reuses `durham-water-4`, whose flat zero-steepness surface has no foam. The intervening change is foam shape only, with unchanged geometry and optics.

The measurement selects orange pixels in screen ROI x285:355,y130:235 using R>55, R>1.6G and R>1.6B, then measures maxY−minY+1. All 120 frames were measured. These are screen-space appearance measurements, not calibrated heights. [Results](evidence/programmable-swell-measurement.json) · [ON settings](evidence/programmable-swell-on-settings.txt) · [OFF settings](evidence/programmable-swell-off-settings.txt) · [ON telemetry](evidence/programmable-swell-on-interaction-stats.txt).

The [current visual review](visual-review.md) includes default style, programmable current lines and contact-only ripple controls. The earlier published clip below remains useful evidence of why the original long swell was inadequate.

## Historical check: published PR1699

[Play the matched 10-second geometry ON/OFF clip](evidence/published1699-waves-comparison.mp4)

The published water has actual vertex displacement, but this longer view confirms that its inherited swell is very gentle. The primary band is only 0.65m in amplitude over 360m wavelength. At 360px image height, the sampled water/sky boundary differs by only 0–1px between ON and OFF. This is not strong evidence of pronounced rolling crests; most obvious motion in this view is shared shading detail.

![Selected frames, ON left and OFF right](evidence/published1699-wave-contact-sheet.png)

Both sides have the same camera, seed, time, wind, flow, mesh resolution and material parameters. The `--geometry` toggle also gates the normals derived from those displaced waves, and consequently changes their foam response. Independent small normal detail remains in the published renderer. Shading differences alone therefore do not demonstrate vertex motion; the water boundary is the limited geometric evidence in this early view.

### Historical capture settings

- Published renderer: `durham-water-3`, SHA-256 `95a179505ba885a6dd0d96392c087f9eb90b209f09b9b47b3aa7518498c64d1d`.
- Seed 42; camera `(14780,-347.61,26600)`, target `(14591.23,-347.61,26533.93)`; approximately 0.95m above the mean water surface, looking against the wind.
- Wind 1, flow 0; 160m cells, radius 2, res2=5; 33 meshes and 198,800 vertices, 640×360 per side.
- Both raw runs contain 180 frames at 15 authored frames per second, shader time 189.000–200.933s.
- The displayed pair uses the first 150 matched frames: exactly 10.000s at 15fps, with no speedup or altered phase. Labels add 30px above the images; the actual render pixels are unchanged.
- The last two seconds of the raw 12-second run are excluded because the rising surface approaches the camera's near clipping plane and exposes a bed strip at the bottom. This is a capture artifact, not proof of a breaking wave. Full raw sequences remain under `/workspace/scratch/refinement/published1699-waves-{on,off}`.

[ON settings](evidence/published1699-on-settings.txt) · [OFF settings](evidence/published1699-off-settings.txt)

The finite capture patch and deliberately low camera make this a diagnostic comparison. Rendering used Vulkan llvmpipe LLVM19; encoded 15fps is authored playback, not hardware performance. No claim is made here that the published swell already meets a stronger visible-wave style target.
