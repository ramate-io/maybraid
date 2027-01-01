# Streaming Black Weir

[Compare GPU detail in Black Weir and three Loom Gate plans](GPU.md)

[Compare the generated districts](Seeds.md) · This page records the [earlier fixed plan](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/profiling/urbanization/black-weir/LOD.md).

## What loaded in the fixed plan

The [quarters example](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/playground/examples/quarters.rs) has one district and a moving sequence of cameras. Its [plan and floor selector](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/urbanization/developments/src/quarters/weir.rs) use the same geometry for all shots. The example selects on the CPU. The HCSG and GPU stages below are the proposed production path.

| Trigger | Result |
| --- | --- |
| Build the quarter | A ten-row table describes both banks. Generate the streets, facades, floor plates with openings, crossings, roof profiles and camera list. No fitted rooms, stair flights or room lights yet. |
| Eye comes within 16 m of a storey | Measure distance to the nearest point of its 3D box. Expand stairs, guards, screens, fittings and two lights on first admission. Include the full two-storey pump in its box. |
| Eye moves | Hold existing floors through 20 m. Keep the nearest 16 eligible floors, with the floor key breaking ties. Capacity can evict a more distant floor early. A stationary camera reuses its previous selection. |
| Floor leaves the set | Despawn its root and children. Mesh and finish handles stay shared for the life of the district. Re-entry reconstructs the same layout. |

The centre of a canal gallery is 15.7 m from its two doors. The 16 m band admits both landing floors there. The 4 m retention margin avoids repeated expansion on small reversals. A [retention stress test](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/urbanization/developments/src/quarters/weir/tests.rs) samples a metre grid over every room and entrance, offering every possible prior key. Of 31,920 samples, 3,144 reached the limit. The current and adjacent stair levels survived all selections. This deliberately overstates competition from prior rooms. Only the camera drives this study. A long view through a window can still miss distant furniture. No actor relies on this selector for footing.

## An enforceable size limit

A floor key is two bytes, one tower index and one level index. The iterator derives all 112 keys from ten shared rows. No per-site vector of 112 room meshes is required. The generator builds just the requested floor. The [room list](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/urbanization/developments/src/quarters/weir/rooms.rs) and [workshop recipes](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/urbanization/developments/src/quarters/weir/trades.rs) share reusable components.

These are seed 73 counts before culling, excluding the separate palm groves. Each named view starts with an empty detail set. A moving camera can retain additional floors.

| Case | Detailed floors | Instances | Triangles | Point lights |
| --- | ---: | ---: | ---: | ---: |
| Skyline | 0 | 3,356 | 132,440 | 0 |
| Canal approach | 3 | 3,686 | 137,040 | 6 |
| Fish counter | 5 | 3,768 | 156,012 | 10 |
| Service street | 11 | 4,339 | 175,728 | 22 |
| Independent worst cases | 16 | 5,382 | 257,832 | 32 |
| Expand everything for comparison | 112 | 13,434 | 435,216 | 224 |

The [budget test](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/playground/examples/quarters/palm.rs) expands all floors individually, ranks them separately by instance count and triangle cost, then adds each heaviest group of 16 to the base. This covers any admitted combination. The maxima need not coincide. The test also caps the logical instance and lamp records at 256 KiB. On this build that is 5,382 × 48 bytes plus 32 × 24 bytes, or **259,104 bytes**. This counts record contents only. ECS storage, vector capacity, the district map, shared assets and GPU buffers are separate costs.

## Proposed production loading schedule

Use [Richmond's existing cell ranges](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/urbanization/richmond/src/layer_config.rs) and [urbanization defaults](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/urbanization/cells/src/generation.rs) for the outer two stages. [DevelopmentNeighborhood](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/urbanization/richmond/src/hcsg.rs) subscribes to overlapping cells, so cell edges affect the actual moment of admission. The inner distances are initial tuning values in metres from the nearest bounds.

| When | Request | Release or fallback |
| --- | --- | --- |
| Generation window, default 3 km | Discover site, seed, pad and connection plan through the terrain dependencies. | Shared HCSG cache policy. No room expansion. |
| Presentation window, default 1 km | Present one compact skyline per site with the major spans, canal and broad fabric silhouettes. | Keep this coverage until replacements are ready. |
| Within 96 m of a plot or crossing | Request separate facade and crossing patches with thresholds, shade structures and window runs. | Return to skyline beyond 120 m once coarse coverage is ready. |
| Within 32 m of a simulated actor, or on its predicted path | Pin walk shapes, stairs, partitions, furniture footprints and use points for the current and next reachable spaces. | Release beyond 40 m only after every actor releases its pin. Never charge these to the visual cap. |
| Within 24 m of a visible entrance or connected landing | Prefetch storey recipes and upload optional detail. Add a lead distance for fast travel based on speed times measured generation and upload latency. | Keep the coarse facade if a job stalls. |
| Within 16 m, or visible through an important opening | Activate room detail. Reuse the example's 20 m release distance and prioritize the current room and next landing. | Under pressure drop distant decoration first. A changed door or view invalidates portal visibility. |
| Every changed view | Submit retained patch ranges and let the GPU select the resident visual level by projected error. | No generation or readback in the draw path. |

## Start with a crossing

Use the pump works, archive and connecting gallery as the first slice. From the pump stair you can see through the portal into a different building. A player can be close to the middle of the span and far from both tower origins. A distance check on either tower would give the wrong answer. Give the span one owner, its own bounds and two named sockets in the plan. Both sockets must agree on the clear width, deck elevation and orientation. Keep the aperture open in every representation.

## What HCSG should own

Follow [RichmondDevelopment](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/urbanization/richmond/src/developments.rs), [Built](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/urbanization/richmond/src/built.rs) and the [shared generation contract](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/lod/lib/src/hcsg/README.md). The names in the table are proposed responsibilities. Each row may yield multiple immutable values.

| Value | Key within the development | Generated once on a worker | Demand |
| --- | --- | --- | --- |
| Site and plan | Site ID, with seed supplied by the session | Pad, canal, reserved plots, tower orientations, street and storey datums, trades, connection graph and bounds | Terrain and district reach |
| Structure | Plot, quay segment or crossing ID | Traversable slabs, rails, stair runs, partitions, portal frames, collision shapes and room adjacency. Generate a bridge once from the plan. | Simulation reach plus connected approach paths |
| Compact visuals | Same owner ID | Roof cut, major fins, wall openings, bridge deck, silhouette cloth and material palette | Full visual reach |
| Interior | Plot and storey ID | Room layout, use points and solid furniture footprints. Derive fine visuals from this layout. | Nearby actors and connected rooms |
| Detailed visuals | Plot face, bridge or storey ID | Runs of windows, rails, lamps, cloth, furnishings and props. Fine expansions can be evicted independently. | Prefetch from coarse bounds, including the far landing of a visible span |

Use stable subkeys from the plan, never an index into the expanded parts vector. Discover by bounds including cantilevers and hanging cloth. Derive the earthwork and building locations from the same plan. Build both landing sockets before expanding either tower, so a bridge never recursively requests both owners. A far site request must not expand the room catalog. Share dependencies through the generation context.

[Richmond hosts](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/urbanization/richmond/src/host.rs) already attach `BuildingWalkShapes` separately. Supply floor, stair, partition, furniture and usage nodes through [BuildingComponents](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/urbanization/buildings/components/src/lib.rs). Keep the stair ramp or treads and interaction anchors stable across visual changes. Admit the next collision segment before an actor reaches a threshold. Keep mutable door, inventory, damage and occupant state in ECS, keyed by the stable element ID.

## What to borrow from Chico

1. **One owner per patch.** Adapt [grove ownership](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/vegetation/chico/src/tree_field/ownership.rs) and [residency](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/vegetation/chico/src/tree_field/residency.rs). Keep a compact lease while workers expand detail. Swap the active range only after upload succeeds. A stale job cannot publish against a replacement generation. Retire disabled ancestors before activating replacements. An unsupported backend uses the existing meshes exclusively.
2. **Persistent descriptor storage.** Use a catalog of bounded ranges like [TreeGroveCatalog](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/vegetation/tree-field/src/catalog.rs). One header per owner points to compact and optional detail ranges. A part record needs a local transform, template index, material index, parent or portal group and error bound. Share templates for stairs, panels, shafts, vessels and rails. Upload changes on admission or edit. Hundreds of identical fittings should cost one range update.
3. **Coarse work on CPU.** Keep [whole-grove culling](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/vegetation/grass-field/src/grove_cull.rs) and [retained per-view spans](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/vegetation/grass-field/src/grove_retain.rs). Use nearest distance to the actual 3D bounds with separate enter and exit distances. An upper gallery and a room directly beneath it can be twenty metres apart. Include rooms visible through portals and windows. At uncertain edges keep both sides. Invalidate retained work on camera, projection, portal, catalog generation or residency changes.
4. **Fine selection on GPU.** A compute pass reads visible spans and selects one resident representation per group using projected error. Start by measuring a one-pixel error budget. Approximate pixel error as world deviation times focal length in pixels divided by nearest positive view depth. Promote when the near plane intersects. Add hysteresis so rails stay stable at a threshold. Preserve the supporting span and both ends when trimming detail, following the dependency rule in [select_wood](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/vegetation/tree-field/src/shaders/select_wood.wesl).
5. **Compact and draw.** Append instance indices into bounded lists grouped by template, material pipeline and detail. Clamp counts and record overflow when finalizing indexed indirect commands, following [finalize](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/vegetation/tree-field/src/shaders/finalize.wesl). Reserve capacity for the structural draw before optional props. Use separate conservative shadow lists. Camera visibility alone cannot decide which tower casts shade into the canal. No per-frame readback is needed to draw.

## Where to spend the budget

The base alone spends 54,208 triangles on 121 tapered forms and 28,056 on 2,338 blocks. Reduce the small posts and plinths first. Use shared instanced runs for the repeated slabs, treads, rails and shelves. Keep the tall cut faces and hanging fabric silhouettes. A full expansion has only 28 mesh keys. A practical GPU catalog can store one shared template per form and resolution, one palette per district, and offsets into common ranges for repeated room types.

For the first GPU prototype, budget 32 bytes per local instance. Three packed pairs of 16-bit values cover local translation and scale, two pairs cover rotation, and three words encode template and material, group, and error or flags. Give each patch its own origin and quantization scale. Check dequantized portal edges against the exact socket coordinates and keep shared structural vertices exact. At the current upper bound the instance stream would occupy 172,224 bytes before headers, templates, lights, visibility lists and draw arguments. Enforce separate fixed capacities for those buffers and count overflow. This is a proposed layout, not a measured GPU allocation.

## Acceptance checks

- Replay the same walk on the current renderer, an always-detailed catalog and the GPU selector. Include the canal approach, stair turns, both thresholds and a view through the opposite portal. Compare matched images, CPU selector parity, opaque coverage and shadow stability.
- Teleport between bridges, reverse at the band edge, close a door, remove an owner during upload and deliberately exhaust detail capacity. Verify one active visual owner, continuous deck coverage, bounded lists, zero stale writes and eventual lease release.
- Measure generation time, frame CPU time, changed upload bytes, resident bytes, selection time, indirect counts, triangles and GPU frame time separately. Check stationary and moving views on target hardware. The software captures here verify appearance only.
