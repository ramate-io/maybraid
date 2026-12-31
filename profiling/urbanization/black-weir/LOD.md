# Streaming Black Weir

This is a design for the next implementation. Today the [quarters example](../../../maybraid/world/playground/examples/quarters.rs) builds an entire quarter, reuses meshes and materials, and spawns an entity per part. The [generator](../../../maybraid/world/layers/urbanization/developments/src/quarters/weir.rs) now separates crossings, tower structure and room fittings. Black Weir still needs a Richmond development, walk colliders and a GPU renderer.

## Start with a crossing

Use the pump works, archive and connecting gallery as the first slice. From the pump stair you can see through the portal into a different building. A player can be close to the middle of the span and far from both tower origins. A distance check on either tower would give the wrong answer. Give the span one owner, its own bounds and two named sockets in the plan. Both sockets must agree on the clear width, deck elevation and orientation. Keep the aperture open in every representation.

## What HCSG should own

Follow [RichmondDevelopment](../../../maybraid/world/layers/urbanization/richmond/src/developments.rs), [Built](../../../maybraid/world/layers/urbanization/richmond/src/built.rs) and the [shared generation contract](../../../maybraid/lod/lib/src/hcsg/README.md). The names in the table are proposed responsibilities. Each row may yield multiple immutable values.

| Value | Key within the development | Generated once on a worker | Demand |
| --- | --- | --- | --- |
| Site and plan | Site ID, with seed supplied by the session | Pad, canal, reserved plots, tower orientations, street and storey datums, trades, connection graph and bounds | Terrain and district reach |
| Structure | Plot, quay segment or crossing ID | Traversable slabs, rails, stair runs, partitions, portal frames, collision shapes and room adjacency. Generate a bridge once from the plan. | Simulation reach plus connected approach paths |
| Compact visuals | Same owner ID | Roof cut, major fins, wall openings, bridge deck, silhouette cloth and material palette | Full visual reach |
| Interior | Plot and storey ID | Room layout, use points and solid furniture footprints. Derive fine visuals from this layout. | Nearby actors and connected rooms |
| Detailed visuals | Plot face, bridge or storey ID | Runs of windows, rails, lamps, cloth, furnishings and props. Fine expansions can be evicted independently. | Prefetch from coarse bounds, including the far landing of a visible span |

Use stable subkeys from the plan, never an index into the expanded parts vector. Discover by bounds including cantilevers and hanging cloth. Derive the earthwork and building locations from the same plan. Build both landing sockets before expanding either tower, so a bridge never recursively requests both owners. A far site request must not expand the room catalog. Share dependencies through the generation context.

[Richmond hosts](../../../maybraid/world/layers/urbanization/richmond/src/host.rs) already attach `BuildingWalkShapes` separately. Supply floor, stair, partition, furniture and usage nodes through [BuildingComponents](../../../maybraid/world/layers/urbanization/buildings/components/src/lib.rs). Keep the stair ramp or treads and interaction anchors stable across visual changes. Admit the next collision segment before an actor reaches a threshold. Keep mutable door, inventory, damage and occupant state in ECS, keyed by the stable element ID.

## What to borrow from Chico

1. **One owner per patch.** Adapt [grove ownership](../../../maybraid/world/layers/vegetation/chico/src/tree_field/ownership.rs) and [residency](../../../maybraid/world/layers/vegetation/chico/src/tree_field/residency.rs). Keep a compact lease while workers expand detail. Swap the active range only after upload succeeds. A stale job cannot publish against a replacement generation. Retire disabled ancestors before activating replacements. An unsupported backend uses the existing meshes exclusively.
2. **Persistent descriptor storage.** Use a catalog of bounded ranges like [TreeGroveCatalog](../../../maybraid/world/layers/vegetation/tree-field/src/catalog.rs). One header per owner points to compact and optional detail ranges. A part record needs a local transform, template index, material index, parent or portal group and error bound. Share templates for stairs, panels, shafts, vessels and rails. Upload changes on admission or edit. Hundreds of identical fittings should cost one range update.
3. **Coarse work on CPU.** Keep [whole-grove culling](../../../maybraid/world/layers/vegetation/grass-field/src/grove_cull.rs) and [retained per-view spans](../../../maybraid/world/layers/vegetation/grass-field/src/grove_retain.rs). Use nearest distance to the actual 3D bounds with separate enter and exit distances. An upper gallery and a room directly beneath it can be twenty metres apart. Include rooms visible through portals and windows. At uncertain edges keep both sides. Invalidate retained work on camera, projection, portal, catalog generation or residency changes.
4. **Fine selection on GPU.** A compute pass reads visible spans and selects one resident representation per group using projected error. Start by measuring a one-pixel error budget. Approximate pixel error as world deviation times focal length in pixels divided by nearest positive view depth. Promote when the near plane intersects. Add hysteresis so rails stay stable at a threshold. Preserve the supporting span and both ends when trimming detail, following the dependency rule in [select_wood](../../../maybraid/world/layers/vegetation/tree-field/src/shaders/select_wood.wesl).
5. **Compact and draw.** Append instance indices into bounded lists grouped by template, material pipeline and detail. Clamp counts and record overflow when finalizing indexed indirect commands, following [finalize](../../../maybraid/world/layers/vegetation/tree-field/src/shaders/finalize.wesl). Reserve capacity for the structural draw before optional props. Use separate conservative shadow lists. Camera visibility alone cannot decide which tower casts shade into the canal. No per-frame readback is needed to draw.

## Where to spend the budget

The seed 73 capture has 5,938 parts from 22 mesh keys, 227,104 triangles before culling, 64 lamp placements and separately generated palms. The full quarter uses 121 packed finishes. Instance counts are neither draw calls nor measured timing.

| Family | Instances | Triangles | First reduction |
| --- | ---: | ---: | --- |
| Block | 4,622 | 55,464 | Instance repeated treads, shelves and casings. Combine opaque runs only where no opening is lost. |
| Shard | 840 | 26,880 | Keep the skyline and broad coloured fins. Fold fine copper edge strips into the surface. |
| Batter | 121 | 54,208 | Lower the tessellation of small posts and plinths. |
| Ellipsoid and ring | 76 | 51,120 | Replace distant fruit, lamp fittings and metal hoops with low-sided templates or paint. Keep the pump wheel silhouette. |
| Frustum | 174 | 16,008 | Select radial resolution by projected radius. |
| Crown and sail | 105 | 23,424 | Retain the suspended cloth profile and large planting masses. |

The first geometry experiment should target the 197 battered, round and ring-shaped pieces. Together they account for 105,328 triangles, about 46% of this study. The largest CPU experiment is batching the blocks. Treat the 64 light sources separately. Keep visible emissive housings and budget nearby real lights by room, range and contribution.

## Acceptance checks

- Replay the same walk on the current renderer, an always-detailed catalog and the GPU selector. Include the canal approach, stair turns, both thresholds and a view through the opposite portal. Compare matched images, CPU selector parity, opaque coverage and shadow stability.
- Teleport between bridges, reverse at the band edge, close a door, remove an owner during upload and deliberately exhaust detail capacity. Verify one active visual owner, continuous deck coverage, bounded lists, zero stale writes and eventual lease release.
- Measure generation time, frame CPU time, changed upload bytes, resident bytes, selection time, indirect counts, triangles and GPU frame time separately. Check stationary and moving views on target hardware. The software captures here verify appearance only.
