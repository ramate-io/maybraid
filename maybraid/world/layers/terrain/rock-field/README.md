# Rock field

Discovery streams rock detail by default on supported adapters. Set
`MAYBRAID_ROCKS=off` to omit structural rocks and their lake headlands.
`debug` colors blocks by owner, marks the smaller LOD in blue and draws
96 m owner bounds. `MAYBRAID_ROCK_STATS=1` enables extra logging and an
asynchronous four-byte copy of each indirect count for validation. Leave
it unset for frame timing. The field requires compute, vertex storage,
indirect execution and four storage buffers per shader stage.

## Formations

Loose boulders favor bands of exposed stone. Narrow upright slabs follow
steep contours, leaving breaks between them. Both reuse the dry support
samples, placement slots and physical hulls of the scattered stone layer.

Each outcrop grows along one strike. A world-space mineral field spans
owner boundaries, with one sample per formation and local variations on
loose stones. Crags, fins, shelves and tors use the same three-ring mesh
in the camera and shadow views. The two smaller chips per block are
GPU-only. Their vertical anchor is the lowest sampled terrain support.

[See the formation studies and world captures](../../../../../profiling/rock-field/variety/README.md).

## Ownership

Each coarse owner runs a bounded sampler against the published Durham cells
and their fill supports. Discovery also waits for the published Richmond
surface and excludes blocks intersecting a building pad or its grading
skirt. The same worker logic applies to actor and camera patches. Other
hosts can omit this integration. A missing dependency defers the owner.
The address of each candidate is independent of the outcome for earlier
candidates. The first 48 accepted structural records fit one slot. A
session restart retires the work and the slot contents. One workgroup per
changed slot generates side fragments into persistent GPU storage.
One invocation per possible piece appends at most one index per view.
The camera drops chips below five pixels, structural blocks below two.
Directional shadow views retain only structural silhouettes.

The fixed upper bound for 81 owners is 3,888 structural records, 11,664
piece slots and 995,652 bytes of shared buffers. Each view reserves another
46,768 bytes. Changed slots cost 3,072 bytes of records plus a four-byte
slot index. Each view writes 96 camera bytes and a 16-byte indirect reset.
These are logical buffer sizes, excluding driver allocation granularity.

## Validation

```sh
cargo test -p terrain-rock-field --lib
cargo build -p maybraid-world --lib
```

Terrain edges can expose a seam between the analytical surface and a coarse
triangle. Rock density is independent of the forest. The draft does not yet
reserve root or grass exclusion areas across the two catalogs.

## Structural play

The second draft adds a Durham height operation downstream of the hydro
correction. For each eligible large lake it picks a shoreline sector from
the original ellipse and rejects it near a river reach. The same station,
direction and resting level define the headland, a 14 m unmodified crossing
and the reef. A survey override for repeatable captures is documented in
[the review guide](../../../../../profiling/rock-field/README.md).
Final bed and resting fill samples gate the dressing. Only water above
the final bed counts as wet.

RockActor neighborhoods hold independent references to the structural
records and each occupied owner gets one static compound. A 48 m margin
allows loading ahead of the actor. Both Avian and `RockIndex.0.first_hit` use the
same cached shape. Each structural block with a half extent of at least
0.5 m gets a convex hull from the three eight-point rings and cap point
of `stone.wesl`. Smaller blocks and degenerate inputs use an inset box.
Distant queries construct shapes lazily after a bounds hit. The radius
of a moving sphere is handled by a shape cast. A convex hull can bridge
concave chips, so individual contact edges still need gameplay checks. The shared gameplay
query joins nonresident hits with the forest provider. It leaves resident
hits to Avian. Queries beyond the loaded actor and visual neighborhoods
do not request more terrain. The GPU chips are decorative.
