# RFC-105 addendum — Adaptive surface sampling

## Decision

Keep terrain composition authoritative. Ask the composed model which topology is safe in a bounded query, then let producers describe where sampling fidelity matters. Rendering, overlay references and collider extraction use the same terrain builder. A change in presentation density must leave the drainage graph and physical wet-column queries unchanged.

## Contract

1. A heightfield certificate permits the upper terrain surface to be represented by one elevation per XZ location. Its domain excludes the bedrock underside. A volume operation intersecting the query, or an unknown bound, selects the existing volumetric path. Vertical sign intervals still accelerate that path. A few vertical probes cannot certify an entire tile.
2. Each elevation operation may emit world-space point, segment, contour or region hints with a target pitch in metres. A hint supplies a nonnegative distance with Lipschitz constant at most one. This permits independent longest-edge splits to agree. A rotated ellipse uses normalized radial distance scaled by the minor radius as a conservative lower bound.
3. Hints can overlap. The finest applicable request wins, subject to the refinement budget. Culling must include the entire halo of a potential shared split. Sample identity depends on the model, tile and resolution. All hint inputs belong in model identity. Cache state and traversal order have no effect on the result.
4. A hint requests density. A hard geometric constraint would require an exact edge or vertex on a prescribed curve. We make no such guarantee in this version. The terrain and resting water share a triangulation, so exposure follows the sampled bed instead of two independently tessellated surfaces.
5. Bound the extra work on ordinary terrain with a single midpoint-error pass. Keep deeper subdivision local to hints. Match equal-pitch edges by world position and preserve existing skirts at mixed pitches. Use a distinct cache revision for the new extraction path.

## Validation

Check a flat plane, an unhinted peak, a narrow off-grid channel, touching tiles with different interior relief and a volume carve. Compare identical cameras at the creek, lake and junction. Report field evaluations, mesh size and construction time separately. A smaller mesh alone does not establish lower CPU cost.

Localized 3D sampling, analytical volume classification, gradients and alternate volumetric backends remain separate experiments.
