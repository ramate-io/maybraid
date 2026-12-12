# Water contacts — issue #1696

## Architecture

`WaterInteractor` is an explicit opt-in hull; the normal player spawn opts in.
Other actors and props can insert it independently. No camera-clearing component,
grass material, buoyancy force, swimming regime, or gameplay resting column changes
are needed. The implementation uses the bounded tagged-actor/world-space upload
pattern from [PR #1648](https://github.com/ramate-io/maybraid/pull/1648), with persistent
events instead of immediate actor displacement.

Each actor owns contact state. A bounded horizontal sweep samples at most 32 points
at 0.5 m intervals, including a vertical crossing when both frame endpoints are
outside the surface band. Entry produces an impact for a downward crossing or a
step for lateral contact. Shallow travel produces distance-spaced steps; deeper
travel produces wakes at the configured interval. Animation systems can increment
`step_sequence` for real footfalls. The default player currently uses distance
spacing because its animation does not publish footfall events. Fully submerged,
airborne, and stationary hulls do not periodically pulse.

Failed queries preserve contact briefly; unpublished water is distinguished from
known dry terrain. Events still expire. A 0.5 s gap, backwards clock, 16 m teleport,
or HCSG session epoch change resets contact. Transient history remains outside HCSG.
The system reads only published immutable water/terrain values. No per-frame mesh
rebuilds or terrain writes are introduced.

Each event carries resting elevation, connected-body key, bounded current drift,
actor heading, kind, strength and birth time. A local 8×8 m mask samples the wet
column at each 0.5 m texel's center and corners. Supercover visibility rays from the
contact discard texels beyond dry barriers, so opposite shores of a peninsula or
separate same-height pools are not illuminated through intervening land. Unknown
samples are conservatively dry. Fragment evaluation additionally gates by exact
24-bit body identity where available, resting elevation and local clearance.

The shader evaluates broken expanding rings in world space, masks wakes behind
the actor, filters their gradients by pixel footprint, and clamps combined slope
and crest light. Current drift is capped at 0.5 m/s and remains clipped to the
original wet visibility domain. Wind wave phase and physics remain independent.

## Budgets and measurements

| Work/storage | Bound |
|---|---:|
| Admitted actors | 64, lowest entity IDs first |
| Sweep queries per admitted actor/frame | 32 |
| New event masks/frame | 2 |
| Columns per new mask | at most 545 |
| Retained events | 64, oldest discarded at saturation |
| Uploaded events | 16 |
| Event lifetime | 2.4 s |
| Shared-material uniform | 1,552 bytes/frame |
| Fragment loop | at most 16 records, constant-time mask lookup |

Selection uses the complete expanding sphere, then prioritizes impacts, steps,
and wakes, followed by eye distance and creation serial. This provides stable ties
without allowing invisible impacts to occupy the visible budget. `WaterInteractionStats`
reports cumulative emissions/drops, active count, upload size, frame query count
and CPU microseconds. The retained vector is bounded; per-actor state disappears
with the entity. The contact pipeline never requests drainage graph construction.

Run the lightweight CPU diagnostic with:

```sh
cargo test -p durham water::interaction -- --nocapture
```

`report_bounded_contact_cpu_cost` prints CPU time for wet-mask construction and
saturated selection, exact mask query count, retained payload bytes and upload
bytes. This synthetic column callback isolates contact bookkeeping; it does not
measure real HCSG column cost or GPU time. Collect `WaterInteractionStats` on the
same rendered route for those integration costs. No GPU measurements are claimed
by this document.

Central validation on 2026-12-12 passed **17 tests, 0 failures**. The diagnostic
reported the following measurements (source: `/tmp/maybraid-interaction-perf.log`):

| Diagnostic | Measured result |
|---|---:|
| Mask construction, 128-event average | 77.04 µs/event |
| Synthetic wet-column calls | 545/event |
| Saturated selection, 4,096-iteration average | 8.57 µs/frame |
| Retained event payload at 64 records | 6,144 bytes |
| Packed shared-material upload | 1,552 bytes/frame |

These are synthetic CPU bookkeeping measurements using a constant wet-column
callback. They **exclude actual terrain/HCSG query cost**, rendering, and GPU work;
they do not establish end-to-end frame cost on a streamed world. The memory figures
describe event payload and uniform bytes, excluding vector allocation metadata and
per-actor ECS storage. Render integration validation is recorded separately.

## Acceptance assessment

The unit cases cover idle, airborne, fully submerged and grazing hulls; fast
vertical landing; a wet strip crossed between dry endpoints; short missed queries;
extended gaps; teleport reset; exact wake spacing and stopping; explicit footsteps;
expiry without queries; same-height dry barriers; wrong-height/unknown water;
world-space mask continuity; zero records; saturation and stable impact priority;
and culling by expanding radius. All 17 tests passed in central validation.

Required rendered evidence remains to be captured: walk/land/swim/stop/leave with
overhead and shoulder cameras, camera orbit, connected cell seams, islands and
separate pools, with current on/off and more than 16 interactors. Rendered comparison
and hardware CPU/GPU timings are not established by unit tests or synthetic masks.

## Limitations

- Wet visibility resolves land at 0.5 m spacing, conservatively eroding shore
  texels whose corners disagree. Sub-grid barriers can be missed; very narrow wet
  channels can be suppressed. This bounded local mask is a deliberate alternative
  to per-fragment terrain sampling, not an exact continuous wet-domain solver.
- Resting elevation tolerance is 0.35 m when constructing the mask and 0.75 m in
  the fragment gate. Very steep reaches lose propagation rather than projecting
  a ring onto an unrelated elevation. Mask bounds also limit late drift/expansion.
- A mask captures the published wet domain at emission. Unknown cells are clipped
  for that event's lifetime, so a newly streamed shoreline may briefly lack a
  portion of a ring. Session restarts remove old events entirely.
- At overload, only two new masks are built per frame and excess events are
  dropped; 64 actor admissions favor stable low entity IDs. GPU selection protects
  visible impacts, but admission is deliberately simple and can starve high IDs.
- The optional body key is a compact 24-bit hash. Height and visibility gates
  remain necessary even when a key is available. The geographic key remains
  authoritative in generation; this compact key is only a shader discriminator.
- Player hull dimensions follow runtime stance resizing. Real animation footfall
  events remain an integration follow-up; distance-spaced shallow steps are the
  production fallback.

## Render integration

The first scripted capture produced no visible wake. Telemetry and source inspection traced this to playground's duplicate `WorldBaseTerrain` resource: `Option<DurhamSurface>` was unavailable, so no contact sampling occurred. Playground now reexports the production resource type, with a regression verifying surface-system availability. The corrected capture shows trailing rings and logs real emitted/active events; see [visual review](visual-review.md) and its per-frame telemetry. Wind and current are disabled for that isolated wake demonstration.

This verifies one deep-water travel/stop/decay route using an inspection capsule, not the complete player animation, impact, shoreline, overload, camera-orbit or LOD matrix. Actual query-inclusive event emission can take tens of milliseconds in this development build; the synthetic bookkeeping figures above must not be used as an end-to-end frame budget.
