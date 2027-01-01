# From neighboring quarters to settlements

The [Richmond hierarchy](README.md#hierarchy) describes transport networks, settlements, neighborhoods and individual developments. [RFC 154 §4.7–4.9](../../../../rfc/rfc-000-000-154-generalized-lod/README.md#47-integration-urbanization-loading) asks for stable placement at chunk boundaries and for teardown and re-entry checks across vegetation, buildings and NPCs. The current implementation starts with a smaller unit that already has an owner, the selected guillotine leaf.

## Two scales of placement

Like [Chico’s forest recipes](../vegetation/chico/src/recipe.rs), Richmond selects a composition before generating detailed geometry. [Settlement](richmond/src/settlement.rs) owns a primary [Richmond development](richmond/src/developments.rs), zero or more neighbors and a path to each neighbor. Bourse and Iron Hall expose compatible street entrances at both ends. The Saffron Exchange has two raised causeways. Ring Hall has a single entrance facing local +Z. The other ten quarter types currently stand alone.

**Between settlements.** [Compare fitted candidates](richmond/src/settlement/centers.rs) across cell boundaries. A procedural center survives only when it outranks every candidate less than 900 m away. Prefer more connected members, then shorter total street length in whole horizontal meters. Break remaining ties by cell salt and ID. Compare candidates before filtering so visiting cells in reverse gives the same result. This can leave large open stretches when a winner loses to a stronger neighbor elsewhere. The 900 m separation is a first tuning choice, measured between centers. Authored sites and the legacy lattice stay independent.

**Within a settlement.** Keep the chosen primary’s setting ID, center and seed. Align the two street centerlines and test each end independently, keeping the complete pads and easing skirts inside one parcel. A failed end leaves the other end available. Water can veto a member or a path. Terrain, trees and rocks see the combined supports. The lower member presents the connecting slabs once, keeping them above its collision cutoff.

- **Market block.** Cities, townships and colonies try a shared terrace first. When Bourse and Iron Hall share a terrace, their centers are 84 m apart and each paved connection is 11 m long. Other combinations use their own reservation sizes and street endpoints. A neighbor can shift at most 5 m from its independent datum. Sample its footprint on a 9 × 9 grid and reject cuts over 3 m or fills over 16 m. Compare the north–south and east–west fits. Prefer more links, then shorter streets. Keep the original axis on ties.
- **Market row.** More dispersed sites and failed terrace fits try ramp lengths of 36, 16 and 72 m in order. With the two landings and berms this gives center distances of 134, 114 and 170 m between Bourse and Iron Hall. Limit the incline to 1 in 8 and sample the center and edges of the 4.8 m path every 2 m. Reject more than 8 m of fill and ridges higher than 5 cm above the planned grade.

## Discovery walks

Use the [native setup](../../../../profiling/urbanization/world-bench/discovery.md#natural-townships) on a fresh save with `MAYBRAID_AGENT_DIAGNOSTICS=1` and `MAYBRAID_DISTRICT_LOG=1`. Leave quarter overrides unset. Each script walks out and sprints back. Check all 12 waypoints and ground support across both links in both directions. Start outside the covered street because a direct outdoor spawn below an overhead span can hit the upper level.

| Script | Start flag | Street in walking order |
|---|---|---|
| [Market block](../../../agent/scripts/discovery-market-block.jsonl) | `--start-at=-9485.659,18728.035` | Iron Hall, Bourse, Iron Hall at 1130.71 m |
| [Market row](../../../agent/scripts/discovery-market-row.jsonl) | `--start-at=2553.946,-7916.502` | Bourse, Iron Hall, Bourse across two ramps |

The graded row crosses these three developments.

| Member in walking order | Seed | Center X, Z (m) | Street Y (m) |
|---|---:|---|---:|
| Bourse | 2649959455 | 2553.946, −7956.502 | 349.46 |
| Iron Hall | 273685412 | 2555.346, −8126.502 | 356.88 |
| Bourse | 3692746077 | 2553.946, −8260.502 | 359.79 |

The [district studies](https://github.com/ramate-io/maybraid/pull/1751) and [world tests](https://github.com/ramate-io/maybraid/pull/1752) provide the buildings. Follow the [Richmond integration](https://github.com/ramate-io/maybraid/pull/1780) for grading, clearings and presentation. Each quarter keeps its own [collision, Kin and resident systems](https://github.com/ramate-io/maybraid/pull/1781). The player should be able to walk in both directions with combat active. NPC travel between sites will require explicit navigation links and streaming behavior.

## Next steps

1. **Street entrances and irregular plots.** Give each development a small set of street entrances with a position, outward direction, width, floor level and permitted approach grades. Verify the approach against the detailed collision geometry for multiple seeds. Keep rectangles for existing developments. Start irregular boundaries with a market made of convex courts and a bent lane. Reserve the union of court and lane supports, include their ease aprons in broad-phase bounds, and leave gaps for water and trees. Test two neighboring plots whose bounding boxes overlap but whose pads do not.
2. **Terrain fitting.** Compare the current single pad with two or three terraces oriented along contours. Sample each terrace and the corridors between them against the pre-development terrain and water. Rank feasible fits by cut, fill, maximum exposed foundation and walking grade. Use retaining walls at drops, ramps on the through route and stairs as shortcuts. Reject an inaccessible terrace before generating detail. Test a dry hillside, stream, saddle and sharp ridge. Record earthwork volumes, maximum slope, supported walking distance and rerun the [stairs checks](https://github.com/ramate-io/maybraid/issues/1783).
3. **Roads between settlements.** Publish usable entrances from the coarse plan before generating geometry. Select a connected set of routes with a small budget for loops. Price distance, slope, crossings and existing roads. Reserve the full width, drainage and bridge approaches. Until a bridge can supply both a deck and support, reject water crossings. Give a cross-cell link one stable owner derived from its endpoint IDs, index every cell it touches and let both sides query the same geometry. Test discovering endpoints in either order, leaving one unloaded and walking back through the seam.
4. **Walls, gates and services.** Trace the perimeter of occupied courts with setbacks for the access road and terrain breaks. Cut gates where roads cross before emitting walls. Place towers on supported corners, drains at low points and lamps, cisterns and service yards on reserved frontage. Preserve a continuous clear walking lane through gates. Verify line of sight, capsule clearance, emergency exits and collision after re-entry.
5. **Density and cost.** Track lone sites, pairs and larger groups by urbanization recipe. Measure extra pads, collision shapes, admissions, actor counts, frame tails and peak memory. Keep a fixed comparison route beside each denser route, as proposed in [#1743](https://github.com/ramate-io/maybraid/issues/1743). Evaluate the [graded paving study](https://github.com/ramate-io/maybraid/pull/1747) for long roads. Share the same grade between rendering, collision and vegetation. Recheck native frame timing using the [profiling procedure](https://github.com/ramate-io/maybraid/issues/1784).
