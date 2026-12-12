# Programmable water presentation

The material separates four effects: geometric swells, surface-contact ripples,
steepness foam, and current lines. Swells displace the existing shared terrain
lattice; there is no per-frame mesh rebuilding or water-only tessellation.
The successful shallow/deep absorption and guarded refraction from the first
refinement remain intact.

## Controls

The [capture CLI guide](../../maybraid/world/layers/terrain/durham-playground/CAPTURE.md)
shows repeatable swell vectors and independent current overrides for rendering
these controls without changing source code.

1. **Swells:** `RefractionWater::set_swells(&[WaterSwell])` accepts up to four
   world-anchored components. Each supplies a direction, nominal amplitude in
   metres, wavelength in metres, signed speed in metres/second, and phase in
   radians. Directions normalize on upload. Empty disables swells. Invalid
   replacements leave the previous set intact. Amplitude accepts 0–2 m,
   wavelength at least 1 m, and speed ±100 m/s; all values must be finite.
2. **Ripples:** the existing bounded surface-contact history produces ripples
   around objects breaking the surface. Its wet/body masks and lifetime rules
   are retained. The independent wind-driven small-normal field is removed;
   a moving surface now comes from displaced swells or actual contact history.
3. **Foam:** full fragment-normal steepness activates foam anywhere, including
   either swell face, graded water and contact perturbations. There is no
   crest-height or leading-face gate. Finite curved patches with quiet gaps limit coverage.
   `foam.xy` is an explicit world XZ pattern axis, `foam.z` a near-bank boost,
   and `foam.w` overall strength. The default axis crosses the default swell
   direction, while current can advect the pattern along its own direction.
4. **Current:** `set_current(velocity, blend, line_strength)` blends a material
   override with cached flow: 0 inherits and 1 overrides. The current draws and
   advects directional lines independently of steepness foam. Line strength is
   separately adjustable with `set_current_line_strength`; zero hides those
   lines without changing flow. Accepted speed is at most 64 m/s, with blend and
   strength in 0–1. This visual override does not change gameplay currents or
   historical contact-event velocities.

The old combined `wave` and `wind_foam` controls are removed. Capture `--wind`
now explicitly scales nominal swell amplitudes before upload; it is not an
additional hidden shader attenuation. Default swells are 360 m / 0.65 m / 7 m/s,
622.8 m / 0.273 m / 5.39 m/s, and 64 m / 0.55 m / 6 m/s. The last component has a
10.67-second period and provides a resolvable rolling shape on fine meshes.

For example, one wave traveling toward increasing Z and a separate visual
current can be authored with:

```rust
water.set_swells(&[WaterSwell {
    direction: Vec2::Y,
    amplitude_m: 0.55,
    wavelength_m: 64.0,
    speed_mps: 6.0,
    phase_radians: 0.0,
}])?;
water.set_shoaling(WaterShoaling {
    gain: 1.35,
    peak_depth: 2.0,
    offshore_depth: 12.0,
    dry_fade_depth: 2.0,
})?;
water.set_current(Vec2::new(0.5, 0.0), 1.0, 0.18)?;
```

## Geometry and shoreline behavior

Vertex and fragment stages use the same bounded sum and analytic derivatives.
Each component is full strength with at least eight samples per wavelength and
fades to zero at four. The 64 m band is full through 8 m pitch and absent at
16 m or coarser; the 80 m outer lattice cannot display an undersampled 64 m wave.
Filtering uses immutable mesh pitch rather than camera distance.

`WaterShoaling` increases amplitude near the bank without changing world phase.
The default maximum gain is 1.35 around 2 m bed clearance, returning to 1 by
12 m. A smooth dry fade becomes exactly zero at zero clearance. The existing
cell-edge envelope remains exactly zero on every boundary, including mixed
resolution edges. Fragment normals include the derivative of both the depth
and edge envelopes.

A local clearance cap also limits the envelope using the sum of absolute
amplitudes that survived pitch filtering. Troughs retain a 5 cm bed margin;
water shallower than 5 cm has no geometric wave displacement. Small swells are
not limited by the amplitude of disabled or filtered-out components. The same
cap is evaluated in both stages and participates in the envelope derivative.

The sum of nominal amplitudes, multiplied by maximum shoaling gain, saturates
at 1.95 m. All components share this scale before local filtering, so removing
an unresolved component cannot amplify another or change its phase. This keeps
all allowed configurations within the existing ±2 m visual culling bounds.
Nominal amplitudes therefore preserve their authored values unless the shared
budget saturates. Edge taper and LOD filtering can further reduce them.

## Static mesh and cache contract

`WaterPitch` adds one `Float32` channel containing actual XZ extent divided by
shared-lattice resolution. The visual channels total 40 bytes per vertex,
4 bytes more than the previous layout. Positions, indices and vertex count are
unchanged. Material specialization and required disk-cache descriptors include
the new channel. The identity suffix advances to `water-visual-v3`, so older
layout entries regenerate instead of rendering without pitch metadata.

## Color, reflection and structure

The baseline grid survived wind/flow-off controls while encoded normals were
smooth. It came primarily from the submerged terrain's deliberate Voronoi crack
field. Optical absorption `(0.36, 0.28, 0.23)` and a smooth 4–10 optical-metre
transmission cutoff retain shallow detail and hide deep bed outlines. Opaque
depth controls the path, while cached bed clearance chooses turquoise shelf
versus deep blue tint. Foreground/offscreen/sky refraction guards remain.

Reflected sky uses three deliberate values with derivative-antialiased band
boundaries. It remains an analytic sky/sun approximation. Foam uses jittered finite curved patches with varied density and quiet gaps;
current uses separate directional ribbons. Their masks crossfade directly as
flow increases. Independent current lines remain visible on flat water. Patch
derivatives are measured before spatial hashing, and subpixel patches fade
out. Strong authored swells can still produce bold foreground foam patches.

## Validation and evidence

All four fog off/on × MSAA off/on WESL/Naga variants pass using pinned Bevy
`762e353` modules. New Rust checks cover the 32-byte swell / 160-byte motion
uniform layout, atomic validation, normalization without changing nominal
metres, and independent current-line controls. Mesh checks cover identical
positions/indices/count, the exact 40-byte channel addition, XZ pitch rather
than vertical-size pitch, serialization of every required channel, the v3
identity, and all four boundary zeros at fine/intermediate/coarse pitches.
The generated-lake diagnostic also checks production pitches 5/20/80 m.

Centralized validation of the corrected implementation passed: 265 tests
(`/tmp/water-refinement-tests4.log`), the generated-lake mesh diagnostic
(`/tmp/water-refinement-mesh4.log`), the final shader/playground build
(`/tmp/water-refinement-build5.log`, confirmed fresh in
`/tmp/water-refinement-build5-final.log`), and the full world check
(`/tmp/water-refinement-world-check4.log`). Rendered controls confirm moving swell geometry, localized contact ripples,
independent current lines and visible water after cache migration/reload.
The strong swell diagnostic still produces bold foreground foam patches.

A numerical sweep over 10,000 four-swell configurations stayed within 1.95 m;
four aligned maximum-amplitude components at maximum shoaling reached exactly
1.95 m. A shore-plus-edge product derivative check differed from central finite
differences by about 1.1e-9. These analytic checks do not replace rendered
silhouette, seam or reload checks.

The clearance-cap check sweeps depths 0–20 m, filtered gains 0/0.5/1 and both
small and maximum-budget swell sets. Displacement remains below both 1.95 m and
`max(clearance - 0.05, 0)`. At 1.5 m clearance the maximum trough is 1.45 m;
the single 0.55 m swell still reaches its intended 0.7425 m shoaled amplitude
at 2 m clearance. The active-cap derivative agrees with finite differences to
about 2.1e-10.

The [visual review](visual-review.md) records the final controls and playback
clips. A fixed marker's visible height varies from 10–64 pixels with swell
displacement, versus 43 pixels throughout the matched disabled control.
Contact-only telemetry records four events that decay to zero. Flat-water
current streaks remain independent of waves and foam. The earlier presentation
review is preserved as [historical evidence](presentation-1699.md).

Hardware GPU cost is unmeasured. Reflections do not include scene objects,
foam remains stylized, and world-anchored directional patterns remain sensitive
to changes in current direction. Cell-boundary taper deliberately attenuates
waves to guarantee compatibility with the shared lattice.
