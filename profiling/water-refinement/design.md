# Water presentation refinement

This change refines color, reflected sky, short surface normals, glints and foam.
The existing long-wave height/derivative helper and vertex entry point are
unchanged. Actual geometric displacement, the shared terrain lattice, cached
clearance/current/body attributes, bank/LOD attenuation, gameplay columns and
contact-history semantics are preserved.

## Findings from the baseline renderer

The player-height view at seed 42, camera `(14743, -346.7, 26600)`, target
`(14743, -348.56, 26800)`, time 2 shows a rectangular pattern near the foreground.
It remains in the wind=0/current=0 control, while the normal-debug view shows
smooth wave bands. The underlying terrain shader deliberately draws a
low-jitter Voronoi crack field (`relief_edge_distance`). Excessively weak water
absorption allows the deep bed's repeated outlines to read like a pattern on the
surface. This is not established as a water normal or mesh grid artifact.

The elevated shelf view, camera `(14743, -332, 26830)`, target
`(14743, -348.56, 26775)`, time 2 exposes strong pale continuous stripes and a
large amount of green bed coloration. Its sampled bed clearance is about 1.46 m
at camera XZ and 3.05 m at target XZ. The matching foam-debug capture confirms
that the repeated bright stripes include actual foam. The old foam uses height-based crest activity even though
the resolved geometric waves are very gentle. The old glint threshold can also
illuminate entire rows of similarly oriented normals.

## Presentation choices

- Absorption coefficients change from `(0.13, 0.055, 0.035)` to
  `(0.36, 0.28, 0.23)` per optical metre at the default depth scale. Deeper bed
  contrast falls faster, while a short path remains clear. Opaque depth still
  controls absorption, with the existing foreground/offscreen/sky guards.
  A smooth artistic turbidity cutoff multiplies transmission from 1 at 4 optical
  metres to 0 at 10. This removes recognizable deep bed outlines while leaving
  shallow paths untouched. Alpha and depth scale affect this optical distance.
- Cached local bed clearance chooses turquoise shelf versus deep blue tint.
  This keeps the body color stable when an opaque submerged actor shortens the
  optical path. The default shallow linear color is `(0.035, 0.42, 0.36)` and
  deep color `(0.008, 0.055, 0.13)`; `water_color.rgb` becomes a neutral-white
  multiplier rather than an unused setting. Alpha still scales absorption.
- The reflected sky has a bright blue horizon and darker upper sky. A smooth
  Fresnel band makes the grazing reflection legible without tinting every view
  angle uniformly. These remain stylized sky reflections, not scene reflections.
- Short shading motion now comes from derivatives of three oblique wave-height
  components with unequal 10.3/17.1/5.7 m wavelengths. Their height is used only
  for shading/foam. It is not extra geometric displacement. Each component
  fades against its own pixel footprint; wind phase is independent of current.
- Foam activity uses the greater of full world-up fragment-normal steepness
  (`length(normal.xz)`) and perturbation relative to the resting normal
  (`length(cross(fragment_normal, resting_normal))`), smoothly responding between
  approximately 3.2 and 10.4 degrees. Steeper graded reaches and wind/contact
  crests therefore both increase activity. The sparse ribbon mask still limits
  coverage on a uniformly sloped reach. The short-wave crest side biases
  activity without requiring high steepness from the 360 m geometric swell.
- Foam forms bent, broken ribbons with width and strength increasing with
  activity. Cross-wind and river-directed masks crossfade as current increases;
  the unsigned axes themselves are never interpolated or sign-aligned.
  Dual-interval advection limits stretching. Bank foam follows local-clearance
  bands and breaks along the bank, independent of screen-space objects.
- Ribbon width, breakup, shore bands and glints use fragment derivatives, and
  unresolved detail fades. Specular rows are reduced to a faint broad response
  plus brighter sparse streaks driven by normal activity. The breakup pattern
  is invariant under reversal of the unsigned ribbon axis, avoiding a phase
  jump where current direction chooses the opposite axis at a bend.
  Total foam remains bounded. The new normal field is not presented as the fix
  for the observed submerged terrain grid.

## Validation

The final shader build passed in the centralized playground build
(`/tmp/water-refinement-build3.log`). The water shader also links and passes
Naga validation for all four fog off/on × MSAA off/on combinations using shader
modules from the pinned Bevy revision `762e353`. A direct source comparison
confirms that the long-wave helpers and vertex entry remain unchanged.

A deterministic 10,000-point probe confirms that the ribbon phase and breakup
are invariant under signed-axis reversal. A separate numerical sweep over
128 directions, nine speeds (including 0.475 m/s), and 32 world positions
checks the final mask crossfade. Maximum mask differences converge from 0.1764
to 0.01781 to 0.001781 as the angular half-step shrinks from 1e-7 to 1e-9
radians. At the specific crossing exposed in review, the superseded axis blend
had a 0.6667 jump; the final mask difference is 0.0000104 at a 1e-10 half-step.
Shore breakup is independent of current angle.

Full-target transmission UV mapping matches depth mapping and Bevy's own
`transmission.wesl`. Numeric full, split and offset viewport coordinate checks
agree. Rendered validation used full viewports; subviewport coverage here is
limited to the formula and numerical checks.

## Observed result

The matched final captures show no visible bed grid in the approximately 12 m
deep still-water control or the grazing view. The approximately 1.46 m shallow
control retains readable bed detail. The shelf preserves turquoise-to-deep-blue
separation with sparse broken foam in place of broad continuous white bands.
The reduced-resolution motion capture retains the sparse moving structure.
The approximately 28% graded reach produces stronger, current-aligned broken
whitecaps, consistent with the full fragment-normal steepness driver.

These observations, exact scenes, images, motion and capture limitations are
recorded in the [visual review](visual-review.md). The still-water control also
confirms that sun-streak decoration disappears when normal activity is zero;
the broad stylized sun response remains visible.

## Limits

Reflections remain an analytic sky/sun approximation and do not reflect scene
objects. Short waves affect shading and foam; actual vertex displacement remains
the existing long swell. Foam is deliberately stylized, and the steep reach
still has recognizable repeated streak motifs. World-coordinate pattern
projection is continuous but angle-sensitive. The optical cutoff is an artistic
turbidity choice rather than a physical scattering model.

Captures used software Vulkan. Hardware GPU cost was not measured, and the
extra analytic wave/ribbon evaluations are not claimed to be free. The captures
cover representative lake, shelf and graded-channel scenes rather than every
water body, camera angle or streaming transition.
