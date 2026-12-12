# Water presentation and current (#1694, #1695)

## Implementation

`WaterMesh` wraps the existing CpuShot builder and uses the same cascade origin,
extent and resolution as terrain. It appends immutable free-surface normal and
bed clearance (16 bytes), XZ velocity/turbulence/edge envelope (16 bytes), and
compact connected-body identity (4 bytes). This is **36 additional bytes per
vertex**; vertex count and index count are unchanged. Cache identity includes the
composed terrain/fill debug identity (including hydrology flow inputs) and an
explicit visual-layout version. The material remains shared. There are no
animation-time mesh builds or HCSG writes.

`WaterSurfaceSample` shares `ComposedWater::column_at` wetness and resting level.
Only the gameplay column is changed to reject bed at or above the surface;
meshing deliberately retains the half-space below water. Representative-point
fill rejection was removed: those probes cannot prove a corner/sliver dry.
Terrain occludes subterranean water and the regular SDF builder handles empty
cells. This is conservative and may retain more fill recipes/empty mesh work.

Hydraulic flow reads the same indexed, normalized surface contributors as the
resting-level blend. It projects gravity onto the resting normal, orients
sloped reaches from high to low, uses explicit plan evidence on flat reaches,
limits lateral drift, fades banks and very shallow water, and bounds speed at
6 m/s. Standing contributors dilute current at lake mouths. The final velocity
is not normalized after junction blending. Zero-length or undirected flat
reaches remain still. The gradient helper belongs to `HydroComplex` and samples
its captured local contributors, avoiding neighbor-complex queries.

The vertex stage uses two world-anchored long waves. Wavelength is at least
360 m (4.5 samples at the outer playable 80 m pitch), amplitude is bounded to
1.42 m total, and shoreline clearance attenuates displacement. Both sides of a
chunk edge taper to zero, including every fine vertex along a coarse edge.
Meshes coarser than 90 m pitch receive shading motion only. Presentation supplies
an explicit local culling AABB padded by 2 m vertically. This guarantees bounded
animation without changing gameplay mean heights or buoyancy.

The fragment stage adds filtered small-scale normals, independent wind phase,
dual-interval current advection, depth absorption, broad reflected-sky bands,
filtered glints and sparse broken shore/crest foam. Both water and opaque depths
are converted to view-space before subtraction. Sky, off-screen refraction,
foreground samples and abrupt depth discontinuities are guarded. Bed clearance,
not opaque depth, controls shoreline foam, so submerged actors do not invent a
shore. Contact gradients from #1696 combine before lighting/refraction.

Seven material settings vectors share one uniform binding; transient contact
history has its own binding. This avoids spending one uniform-buffer slot per
setting on modest devices.

## Inspection controls

Public `RefractionWater` settings used by the capture frontend:

| Field | Channels |
| --- | --- |
| `wave` | amplitude, wavelength, speed, short-normal strength |
| `wind_foam` | wind X, wind Z, shore foam gain, crest foam gain |
| `debug` | view mode, time override (`-1` live), current multiplier, geometry multiplier |

Modes: 0 beauty; 1 displacement; 2 normals; 3 foam; 4 velocity X/Z and turbulence.
Setting wind XY to zero disables wind-driven waves while preserving current.
Time override fixes wind/current texture phase for reproducible captures; the
contact-history uniform has its own capture clock supplied by #1696.

## Verification

The new water WESL and disturbance helper successfully link against the actual
Bevy shader modules and pass Naga validation in all four fog off/on × MSAA
off/on combinations. This offline check caught two reserved WESL identifiers,
which were corrected before capture. Runtime pipeline/binding validation remains
separate. The narrow validation program was run from `/tmp/validate-water-wesl.rs`
against already compiled dependency libraries; it is not a permanent test runner.


Meaningful regressions added (central test execution and measured results are
recorded by the integration report):

- Tilted and reversed reaches flow downhill, level directed reaches flow, and
  unmarked level/zero-length reaches stay finite and still.
- Still lakes, lake-mouth dilution, banks/dry samples, bends and Y junctions.
- Adjacent independently indexed complexes and reconstruction reproduce the
  same boundary normal, velocity, clearance and body identity.
- Visual samples preserve resting gameplay columns and encode body identity as
  an exact 24-bit vertex float.
- Mixed 160/320/640 m boundary envelopes rest at zero; coarser overview meshes do
  not displace undersampled waves.
- Actual CpuShot water meshes carry finite attributes and a versioned identity.
- Bed-at-surface and exposed islands are dry gameplay columns while the meshing
  half-space remains intact.

## Acceptance limits pending rendered inspection

Static correctness tests do not establish aesthetic acceptance. Runtime shader
compilation, matched before/after screenshots, moving player-height/grazing/
overhead views, reduced-resolution shimmer inspection, ring crossing/reload
captures and timing measurements remain integration requirements. CPU/GPU frame
times and mesh-build cost must be measured, not inferred from the static design.

The guaranteed rest-edge taper can reveal a repeated calm grid under strong
waves; inspect this specifically. A future transition scheme could interpolate
coarse-edge waves instead, at additional topology/LOD coordination cost. The
current long-wave wavelengths are deliberately conservative; smaller geometric
waves require resolution-specific phase-safe edge treatment. Reflections are
stylized sky shading, not reflected scene geometry. The compact body key can
collide and is an effect mask, not a gameplay identifier; #1696 additionally uses
height and wet-path masks. Narrow channels below the shared terrain sampling
pitch retain the existing lattice limitations.

## Actual renderer inspection

The Vulkan llvmpipe pipeline successfully rendered the generated lake with the shared disturbance helper loaded. [The capture review](visual-review.md) includes a matched original/revised overhead camera, revised wet/dry pair and a player-height grazing view. The grazing view shows broad wave bands but understated foam, and a visible refracted grid pattern near the foreground. This is not a claim that the Breath-of-the-Wild-inspired aesthetic or the full LOD/current/interaction matrix has been accepted.

## Wave geometry requirement

Rolling waves use real vertex displacement in `RefractionWater`'s selected vertex shader: the shader adds the analytic long-wave height to world-space Y before calling `position_world_to_clip`. The fragment shader derives matching wave gradients plus smaller surface detail. `--geometry 0` removes geometric displacement, and debug mode1 visualizes interpolated displaced world Y minus resting world Y. The capture review includes matched on/off views and motion at a selected grazing crest. Contact ripples/wakes remain surface detail; the explicit geometry requirement here applies to rolling waves.

## Persistent cache correction

Repeated renders exposed Bevy's default deserializer dropping custom vertex attributes from otherwise valid disk-cache payloads. Mesh recipes now declare their required custom channels; the generic disk cache registers those descriptors, checks their value formats, and treats incomplete entries as misses. Water declares all three channels, while Arc and mesh-handle wrappers forward the contract. Existing payloads retain the data and require no key change. Three persistent-file regressions cover exact round trips, missing channels and mismatched formats.
