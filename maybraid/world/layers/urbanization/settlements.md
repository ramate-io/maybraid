# From neighboring quarters to settlements

The [Richmond hierarchy](README.md#hierarchy) describes transport networks, settlements, neighborhoods and individual developments. [RFC 154 §4.7–4.9](../../../../rfc/rfc-000-000-154-generalized-lod/README.md#47-integration-urbanization-loading) asks for stable placement at chunk boundaries and for teardown and re-entry checks across vegetation, buildings and NPCs. The current implementation starts with a smaller unit that already has an owner, the selected guillotine leaf.

See the [proposed settlement catalog](settlement-catalog.md) for standalone sites, eight moderate families and four large cities, using Crossmarket as the moderate reference and Three Markets as the first large performance study.

## Three Markets

[Three Markets](richmond/src/settlement/three_markets.rs) is an opt-in Discovery study on a hillside centered at X −9,720 and Z 18,680. The 1,960 m square reservation protects room for a transition back to countryside. An overlapping authored site takes priority. Leave `MAYBRAID_THREE_MARKETS` unset for ordinary Discovery selection.

On the standard Discovery terrain, run the [west-to-east walk](../../../agent/scripts/discovery-three-markets.jsonl) with a fresh save. The walk starts outside the cloth market and crosses the weighing square and food market before leaving by the eastern road.

```sh
export MAYBRAID_SAVES="$(mktemp -d)" MAYBRAID_AGENT_EXCLUSIVE=1
export MAYBRAID_ASSETS="$PWD/maybraid/assets" MAYBRAID_SKY_PHASE=0.56 MAYBRAID_CANOPY_SHADOWS=proxy
export MAYBRAID_THREE_MARKETS=42 MAYBRAID_FULLSCREEN=1 MAYBRAID_SHADOWS=low
export MAYBRAID_AGENT_DIAGNOSTICS=1 MAYBRAID_DISTRICT_LOG=1
export MAYBRAID_VISUAL_STYLE=sharp MAYBRAID_VSYNC=off
cargo run --locked --release -p maybraid --bin maybraid -- \
  --start-at=-10611,18492.607 \
  --agent-script maybraid/agent/scripts/discovery-three-markets.jsonl \
  --agent-events "$MAYBRAID_SAVES/events.jsonl" --agent-quit
```

On a 3840 × 2160 display, Sharp draws 3D at 1920 × 1080 and presents it with a full-resolution UI. Native draws directly to the fullscreen window. Borderless fullscreen follows the display even when `MAYBRAID_RESOLUTION` requests a smaller window. Check the active target in the log before comparing runs.

For a north-to-south check, use the [79-waypoint gate walk](../../../agent/scripts/discovery-three-markets-gates.jsonl) with `--start-at=-9909,18415.16` in a separate fresh save. It turns onto Palm Court’s tram boulevard and the Orra entrance, passes through both central Bourses, visits Ring Hall and ends inside the Court of the Two Suns. This checks street access. Interior stairs and upper storeys need separate tests.

For a shorter test, use the [58-waypoint commons walk](../../../agent/scripts/discovery-three-markets-commons.jsonl) with `--start-at=-9798.5,18682.25` and the same seed. Pass through the Palm Row, take the path around the flower pool to Ring Hall’s entrance, return along the paved edge and leave by the Rental Court.

The [alley replay](../../../agent/scripts/discovery-three-markets-alley.jsonl) starts at `--start-at=-9184.058,18730.146` on seed 42. It leaves the food market approach, turns through the two lanes, descends 1.3 m to the rear door and retraces the 12 waypoints uphill.

For the [attached medina replay](../../../agent/scripts/discovery-three-markets-medina.jsonl), start at `--start-at=-9860.658,18417.55` on seed 42 opposite Palm Court. Take one branch around the covered well, cross the service lane and return on the other side of the well. The 44-waypoint round trip is about 271 m, including the approaches.

At the same start on seed 42, run the [five-storey shop replay](../../../agent/scripts/discovery-three-markets-lofts.jsonl) to walk into the middle shop of the angled wing, climb the four switchback stairs, turn in the furnished bedroom and return to the street. Check player height as well as all 53 waypoints. Each storey repeats the same horizontal coordinates. Player Y should rise from about 1138.05 to 1149.61 m and return through 1146.69, 1143.78 and 1140.87 m to the starting height.

The [four-storey corner stair replay](../../../agent/scripts/discovery-three-markets-corner.jsonl) uses that same start. Take the opposite branch to the shop facing the well. The second flight turns along the rear wall and exits into the room. Walk back across each floor to pick up the next stair. Verify 48 waypoints and a climb from Y 1138.05 to about 1146.78 m, then a return to street height.

### How the city grows

- The [street plan](richmond/src/settlement/three_markets/plan.rs) varies market positions, turns and relative demand. Try layout seeds 42, 43 and 44 to favor wholesale, cloth and food respectively. The terrain stays fixed. The recorded waypoints apply only to layout 42.
- Six market developments share three squares. The [block fitter](richmond/src/settlement/three_markets/blocks.rs) reserves downtown precincts first, then fits full blocks along avenues, side streets and lanes in that order. Only after that can a shallow commercial arcade claim leftover frontage on a busy street. A block meets its street at the height of the entrance. Projecting its footprint onto both sets of axes keeps angled blocks clear of one another and the street network. Water and excess relief at the corners veto a site.
- On seed 42, the two Bourses face the central wholesale square. Facing north (negative Z), Palm Court lies to the northwest, Orra to the northeast, Ring Hall to the southwest and Court of the Two Suns to the southeast. The long approach to each larger precinct follows the bend of the main road. A short path joins the actual entrance to its street. An oblique intersection can rule out a site on other seeds.
- The cloth square to the west pairs Saffron Exchange with an Iron Hall. Two Iron Halls flank the eastern food square. These trades describe the plan. The simulation does not yet assign distinct economies to them.
- Seed 42 has 49 medina blocks, 22 shop lanes, 22 rental courts, 9 open alley blocks, 11 Palm rows and 16 shallow arcades. [Shop lanes and courts](developments/src/quarters/hollow/block.rs) share River Hollow’s stairs and room selection, Dusk Chime timber houses and regional shop styles. Market booths and textile racks occupy the cross courts. [Palm rows](developments/src/quarters/modern/loom.rs) group four towers of four to eight floors around a common walk. Liminal cells fill remaining gaps with small shops, benches, stalls, fountains and planting.
- Each alley block fits 18 two- to five-storey shop houses on two terraces. The first lane meets its street. The second samples the hillside, with a maximum rise or fall of 1.3 m across a 10 m ramp. Opposite gaps in the inner rows force a turn past a work shelter and a kitchen garden. A rear footpath takes its elevation from the second lane. The floors, stairs and distant facades all use the same storey count.
- The [attached medina](developments/src/quarters/hollow/medina.rs) is a Development cell with its own floor plan. It takes a share of the deeper interior plots along avenues and streets, leaving outlying lanes to looser housing. Each terrace has twelve attached homes. A seed selects either a curving lane with a straight party line or two wings turning independently by 18–26 degrees at the entry. The wings split the approach around a covered well. Both branches rejoin a cross street. The inner passages sit on opposite sides of the block, so a crossing takes two turns through shops and a third lane lined with workshops. Lime plaster, timber, tile and shuttered bays carry the market materials up the frontages. River Hollow stairs and room selection serve all 24 homes, each with two to five playable storeys. The rooms above the gates and closed workshop fronts on the service ramp are scenery.
- Both alley types use [two-flight timber stairs](developments/src/quarters/hollow/stairs.rs) with 1.64 m landings. Houses at least 6.96 m wide can turn the second flight along the rear wall. The others use switchbacks. A single layout per address determines the floor opening, joists, rails and furniture on every storey. The clearance test walks the furnished routes with a 0.50 m radius and 2.10 m height, the upper limits of the player-scale biped group. It does not establish clearance for larger creatures.
- [Streaming](../../lib/src/quarters.rs) uses one mesh per distant housing block. At 79 m from its center the block becomes eligible for the full structure, collision, planting and residents. On departure it keeps that detail through 105 m. Floor demand follows the existing River Hollow and Palm Court plans. The nearest pending cell wins each frame. Material owners accumulate the bounds of all their batches, including newly admitted rooms, so camera and shadow passes can skip whole groups safely. Before submitting individual draws, the renderer also checks whether any part of a batch could still be in range. This includes the full bounds of grouped parts and the extra 25% retention distance used by the GPU.

### Between the blocks

After all developments have claimed their land, the [commons fitter](richmond/src/settlement/three_markets/commons.rs) looks for facing rear exits within each market neighborhood. A candidate needs at least two independent approaches, clear of streets and other plots. The fitter checks water, terrain relief and a maximum path grade of 13.5%. A spare entrance can link to the paved edge of Ring Hall. The settlement owns those paths as Connectivity cells.

The [public-space generator](developments/src/quarters/courts/commons.rs) leaves a walk around a shaded well, flower pool, market fountain, roofed waystone or bronze armillary sphere. It reserves the path mouths before placing stalls, seats, lighting and planting around the rim. The connected paths share their elevations with the ornamental landings beside them. Services and planting share a Liminal cell with their courtyard, so each bench or flower bed can appear without a separate streaming owner. The generator leaves a site alone when no two exits can share it.

On seed 42, six shared courtyards have 16 connecting footpaths. The paths and Ring Hall have 43 small landings between them. These are grouped into seven additional Liminal cells and six Connectivity cells. The full layout contains 139 developments, 68 Liminal cells and 72 Connectivity cells.

The 48 × 32 m arcade keeps two facing rows of four homes, their rooms, a market passage and the shop booths. Full blocks occupy 48 × 64 m. The common footprint still repeats from above, especially at the transition to distant detail.

In the central 500 m square on seed 42, the development reservations cover 57.7% of the land. To reproduce this measure, clip each rotated development rectangle to the square and sum its area. Use the quarter reservation, including its yards, and exclude street and liminal cells. The first development’s larger HCSG search bounds would count the entire settlement. The study tests circulation inside one settlement. Regional roads and general placement of large cities remain separate work.

## Two scales of placement

Like [Chico’s forest recipes](../vegetation/chico/src/recipe.rs), Richmond selects a composition before generating detailed geometry. [Settlement](richmond/src/settlement.rs) owns a primary [Richmond development](richmond/src/developments.rs), zero or more neighbors and a path to each neighbor. Bourse and Iron Hall expose compatible street entrances at both ends. The Saffron Exchange has two raised causeways. Ring Hall has a single entrance facing local +Z. The other ten quarter types currently stand alone.

**Between settlements.** [Compare fitted candidates](richmond/src/settlement/centers.rs) across cell boundaries. A procedural center survives only when it outranks every candidate less than 900 m away. Prefer more connected members, then shorter total street length in whole horizontal meters. Break remaining ties by cell salt and ID. Compare candidates before filtering so visiting cells in reverse gives the same result. This can leave large open stretches when a winner loses to a stronger neighbor elsewhere. The 900 m separation is a first tuning choice, measured between centers. Authored sites and the legacy lattice stay independent.

**Within a settlement.** Keep the chosen primary’s setting ID, center and seed. Align the two street centerlines and test each end independently, keeping the complete pads and easing skirts inside one parcel. A failed end leaves the other end available. Water can veto a member or a path. Terrain, trees and rocks see the combined supports. Each internal street is its own Connectivity cell. Using the lower endpoint as the vertical datum keeps all the slabs above the collision cutoff.

- **Market block.** Cities, townships and colonies try a shared terrace first. When Bourse and Iron Hall share a terrace, their centers are 84 m apart and each paved connection is 11 m long. Other combinations use their own reservation sizes and street endpoints. A neighbor can shift at most 5 m from its independent datum. Sample its footprint on a 9 × 9 grid and reject cuts over 3 m or fills over 16 m. Compare the north–south and east–west fits. Prefer more links, then shorter streets. Keep the original axis on ties.
- **Market row.** More dispersed sites and failed terrace fits try ramp lengths of 36, 16 and 72 m in order. With the two landings and berms this gives center distances of 134, 114 and 170 m between Bourse and Iron Hall. Limit the incline to 1 in 8 and sample the center and edges of the 4.8 m path every 2 m. Reject more than 8 m of fill and ridges higher than 5 cm above the planned grade.

## Life off the market street

Once a settlement wins its site and has at least one link, [Richmond fits the side streets](richmond/src/settlement/courts.rs). Each Bourse or Iron Hall has four potential courts, one on either side of each entrance. Try two rows of buildings first. Where the slope, water or parcel boundary rules those out, try a single row, then leave the corner open. Each court shares its market’s floor height and the same 9 × 9 cut and fill test as the market block. The edge of a deep court varies from 66 to 80 m from the development center. A shallow court reaches 49 m.

[The buildings and their public spaces](developments/src/quarters/courts.rs) share a Liminal cell beside their market. Cross streets pass produce stands and benches into lanes with small shops and furnished homes. Deeper courts have a second row of residences overlooking garden seats and a fountain. Taller houses have a usable ground floor and closed upper stories. On graded links, try a small shop or stall on each side about every 12 m. Fit each landing at its own turnoff height and keep its grading clear of the through path.

[Local residents](../../lib/src/quarters/residents.rs) walk a ten-stop circuit past a stall, a house and a rest area. Survey the entire loop against the built geometry before placing two residents. When the Liminal cell unloads, its household hosts and local routes retire together. These circuits stay within one quarter. The shops and water features do not simulate trade or utilities.

### Rounded market commons

An exposed end can narrow to one row of houses. Each market also tries one [round common](developments/src/quarters/courts/green.rs) beyond the back lane. Compare the feasible corners by the sum of absolute cut and fill over 81 terrain samples. Project the sample grid onto concentric rings to follow the circular perimeter. A failed common leaves its adjoining lane intact.

The common has a radius of 19.5 m. Five doors face the well. Short walls frame the entrance and follow the curved terrace. A separate residential walk loops around the well. The housing street remains straight where it serves the original market entrances.

### Open and closed markets

The recipe selects the street layout. [MarketEnclosure](richmond/src/settlement.rs) describes the fitted edge independently. Each anchor seed gets one deterministic vote for a closed or open market with equal probability. The seed combines the world seed and the parcel salt, so adjacent settlements in one world can differ. A single development has no market enclosure.

**Closed.** On a shared terrace of Bourses and Iron Halls, [fit a perimeter](richmond/src/settlement/perimeter.rs) around the actual plots. Project the occupied rectangles and circles along 16 directions, add 9 m, and intersect adjacent lines. A planted walk follows that envelope with the wall outside it. Both gatehouses align with the public street. This is a Connectivity cell owned by the settlement. Each gate approach ends just beyond its threshold.

Check the land under the center and both edges of each stretch at intervals of up to 3 m. Water, excessive earthwork, a blocked approach or an apron outside the parcel cancels the entire circuit. The original housing and streets survive. Graded rows and failed perimeter fits use the open layout, so the overall frequency of closed markets depends on the landscape.

**Open.** Keep the local garden walls. Try one or two groups of homes on each flank, and one off the street at each exposed end. Offset each group separately from the actual edge of the earthworks. Place two to four detached houses looking into a shared yard, then try a well and trees among them. The seed varies the number of groups, distances, bearings and house styles. Individual lots can fail. This can leave one or two buildings on a steep flank and a full cluster on the next.

A [hill house](developments/src/quarters/courts/outlying.rs) stands on stone piers. Admit up to 3.6 m of relief across a 14.6 m square. Try the courtyard bearing first and rotate the veranda in 45° steps if necessary. Require the ground under the foot of the stairs to be within 1.4 m of the floor at the middle and both edges. These yards use the raw ground for circulation. Residents still follow the surveyed market routes.

### Outside the built edge

[Outlying sites](richmond/src/settlement/outskirts.rs) follow the ground beyond the last terrace, wall or easing skirt. Try a few working yards on either flank and near the approaches to the two ends. Vary the angle and the distance from the market. Leave a gap wherever a candidate meets water, a neighboring lot, a parcel boundary or existing earthworks. The approach to the gate remains open. On an open market, additional clumps of trees can take root on the existing sloped banks. Sample the terrain after grading for these roots and keep them off the walking surfaces.

Each [cottage, open hay store and covered well](developments/src/quarters/courts/outlying.rs) samples a 5 × 5 grid. Fit the deck or posts to the high side and let the footings reach down the slope. Reject more than 1.25 m of relief for cottages and 1.7 m for stores and wells. Individual fruit trees follow the ground behind the yards. These lots clear vegetation and exclude overlapping boulders within their own bounds. They add no terrain pads. They share the nearest market’s Liminal cell.

### Winding footpaths

A separate [Connectivity cell](richmond/src/settlement/footpaths.rs) links detached houses to the open market. Lanes start at side gates and outer street entrances. On a 3 m grid, each possible step pays for distance and grade. Exclude buildings, the reserved market floors and the through road. A successful route joins the network so the next house can branch from it. The routes follow existing ground, add no pads and exclude trees and boulders from the walk.

[Ochre paving](developments/src/quarters/site.rs) follows the smoothed centerline and samples both shoulders of every reach. Round landings cover sharp turns and the foot of the porch steps. Reject a route when the available grade, water or search budget prevents a safe fit. The network can leave isolated yards on steep slopes. It does not guarantee a ring or change resident navigation. No lane crosses into another settlement.

## Discovery walks

Use the [native setup](../../../../profiling/urbanization/world-bench/discovery.md#natural-townships) on a fresh save with `MAYBRAID_AGENT_DIAGNOSTICS=1` and `MAYBRAID_DISTRICT_LOG=1`. Leave quarter overrides unset. The through routes include a walk and a return sprint. The hillside footpath route walks both ways. Check ground support across both links in both directions. The three through walks have 12 waypoints each. The 18-waypoint court walk also enters a home, visits a garden and returns through the opposite court. Start outside the covered street because a direct outdoor spawn below an overhead span can hit the upper level.

| Script | Start flag | Street in walking order |
|---|---|---|
| [Market block](../../../agent/scripts/discovery-market-block.jsonl) | `--start-at=-9485.659,18728.035` | Iron Hall, Bourse, Iron Hall at 1130.71 m |
| [Housing courts](../../../agent/scripts/discovery-market-courts.jsonl) | `--start-at=-9485.659,18728.035` | Both sides of the Bourse in the market block |
| [Open block](../../../agent/scripts/discovery-market-open.jsonl) | `--start-at=-8573.127,18793.418` | Iron Hall, Bourse, Iron Hall at 1081.38 m with freestanding houses |
| [Gates and common](../../../agent/scripts/discovery-market-gates.jsonl) | `--start-at=-9485.659,18750.035` | 26 waypoints through both gates, along the wall and around the well |
| [Hillside footpaths](../../../agent/scripts/discovery-market-footpaths.jsonl) | `--start-at=2632.672,-8283.252` | Walk 88 waypoints from a side gate to a detached home and back |
| [Market row](../../../agent/scripts/discovery-market-row.jsonl) | `--start-at=2553.946,-7916.502` | Bourse, Iron Hall, Bourse across two ramps |

The graded row crosses these three developments.

| Member in walking order | Seed | Center X, Z (m) | Street Y (m) |
|---|---:|---|---:|
| Bourse | 2649959455 | 2553.946, −7956.502 | 349.46 |
| Iron Hall | 273685412 | 2555.346, −8126.502 | 356.88 |
| Bourse | 3692746077 | 2553.946, −8260.502 | 359.79 |

The [district studies](https://github.com/ramate-io/maybraid/pull/1751) and [world tests](https://github.com/ramate-io/maybraid/pull/1752) provide the buildings. Follow the [Richmond integration](https://github.com/ramate-io/maybraid/pull/1780) for grading, clearings and presentation. Each quarter keeps its own [collision, Kin and resident systems](https://github.com/ramate-io/maybraid/pull/1781). The player should be able to walk in both directions with combat active. NPC travel between sites will require explicit navigation links and streaming behavior.

## Settlement cells

Each settlement owns a coarse plan of Development, Liminal and Connectivity cells. All connections in this plan begin and end within the same settlement. Routing between settlements is deferred. A cell’s role describes its obligations to other cells, independently of size. The [settlement](richmond/src/settlement.rs) stores terrain supports, members, street alignments and fitted plots. The [cell plans](richmond/src/built.rs) give those roles independent scene roots before any detailed geometry is built.

| Role | Example | What must survive at a distance |
|---|---|---|
| Development | Bourse, Iron Hall, a residential block | Massing, foundation, public entrances and required through walks |
| Connectivity | Street, bridge, gate, wall | Continuous alignment, grade, crossings and openings. A wall blocks movement except at its gates. |
| Liminal | Terrace of shops, garden, courtyard, small houses | Occupied ground, any substantial silhouette and reserved access. Benches, wares and individual actors can load nearby. |

A garden path used only by its own houses can stay inside the liminal cell. If it is the only route to another block, give the route its own Connectivity cell. This distinction lets a missing shop leave an empty plot without breaking the way home. All three roles can reuse the same building and paving generators.

1. Select destinations and entrance elevations together with a feasible circulation network. Reserve the entire road width and gate openings before fitting frontage. The settlement owns each connection once, independent of which endpoint loads first.
2. Fit the remaining spaces locally. On a hillside, bend a lane along the contour, step houses down from it and leave a wet hollow open. Derive the visible edge from occupied footprints and paths. Use the parent rectangle for queries only. A formal plan can justify a straight perimeter with a wall, gates, a boulevard or a ring road.
3. Keep the coarse plan stable across levels of detail. Stream in parts, collision and residents around the player, retaining support and obstacles for any actively simulated route. Test unloading either market while crossing a bridge and dropping a garden at the edge of view without losing the adjacent footpath.

[Streaming](../../lib/src/quarters.rs) admits one cell per frame, nearest first. Major developments and streets enter within 700 m. Measure streets from the nearest point on their centerline. Liminal cells enter within 530 m of their market. Each cell has a further 100 m of retention. Grouping adjoining plots into one Liminal cell per market bounds the number of material catalogs. Local garden walls retire with these plots. The perimeter walk streams separately with its gatehouses. Open-market footpaths share one separate root with a 700 m admission radius. The shared street has independent collision and remains available even when both endpoint meshes are absent.

## Next steps

1. **Street entrances and irregular plots.** Give each development a small set of street entrances with a position, outward direction, width, floor level and permitted approach grades. Verify the approach against the detailed collision geometry for multiple seeds. Keep rectangles for existing developments. Start irregular boundaries with a market made of convex courts and a bent lane. Reserve the union of court and lane supports, include their ease aprons in broad-phase bounds, and leave gaps for water and trees. Test two neighboring plots whose bounding boxes overlap but whose pads do not.
2. **Terrain fitting.** Compare the current single pad with two or three terraces oriented along contours. Sample each terrace and the corridors between them against the pre-development terrain and water. Rank feasible fits by cut, fill, maximum exposed foundation and walking grade. Use retaining walls at drops, ramps on the through route and stairs as shortcuts. Reject an inaccessible terrace before generating detail. Test a dry hillside, stream, saddle and sharp ridge. Record earthwork volumes, maximum slope, supported walking distance and rerun the [stairs checks](https://github.com/ramate-io/maybraid/issues/1783).
3. **Internal circulation.** Connect the entrances of the settlement’s own blocks, reserving road width, drainage, crossings and accessible approaches. Include a loop around a block where it provides a second useful route. Reject unsupported water crossings. Test walking a link in both directions with the two bordering blocks loaded in either order.
4. **Walls, gates and services.** Try short retaining walls where a full circuit fails. Place drains at low points and service yards on reserved frontage. Preserve a continuous clear walking lane through gates. Verify line of sight, capsule clearance, emergency exits and collision after re-entry.
5. **Density and cost.** Track lone sites, pairs and larger groups by urbanization recipe. Measure extra pads, collision shapes, admissions, actor counts, frame tails and peak memory. Keep a fixed comparison route beside each denser route, as proposed in [#1743](https://github.com/ramate-io/maybraid/issues/1743). Evaluate the [graded paving study](https://github.com/ramate-io/maybraid/pull/1747) for long roads. Share the same grade between rendering, collision and vegetation. Recheck native frame timing using the [profiling procedure](https://github.com/ramate-io/maybraid/issues/1784).

## Crown of the Ridge

[Crown of the Ridge](richmond/src/settlement/crown_ridge.rs) is an opt-in mountain city ([#1796](https://github.com/ramate-io/maybraid/issues/1796)) on a 1,960 m square reservation centered at X 10,000 and Z −6,700. Set `MAYBRAID_CROWN_OF_THE_RIDGE` to a layout seed. The terrain stays fixed. Leave the variable unset for ordinary Discovery. `MAYBRAID_THREE_MARKETS` takes priority when both are set.

```sh
export MAYBRAID_SAVES="$(mktemp -d)" MAYBRAID_AGENT_EXCLUSIVE=1
export MAYBRAID_ASSETS="$PWD/maybraid/assets" MAYBRAID_CROWN_OF_THE_RIDGE=42
export MAYBRAID_AGENT_DIAGNOSTICS=1 MAYBRAID_DISTRICT_LOG=1 MAYBRAID_VSYNC=off
cargo run --locked --release -p maybraid --bin maybraid -- \
  --agent-script maybraid/agent/scripts/discovery-crown-of-the-ridge.jsonl \
  --agent-events "$MAYBRAID_SAVES/events.jsonl" --agent-quit
```

Each replay carries its own start position and applies to seed 42. The signature walk starts at X 10,286.2, Z −6,294.65. Waypoints are planar, so compare the player heights in the events file with the heights noted in each replay.

| Replay | Route |
|---|---|
| [Signature walk](../../../agent/scripts/discovery-crown-of-the-ridge.jsonl) | About 1.5 km from a tenement home up through the Saffron steps, the stair market and the through hall, across the high crossing to the civic summit and down an independent road. |
| [Through hall](../../../agent/scripts/discovery-crown-of-the-ridge-hall.jsonl) | Enter the hall from the lower street, climb two storeys, leave by the upper door, walk onto the crossing and return. |
| [Crossing](../../../agent/scripts/discovery-crown-of-the-ridge-crossing.jsonl) | Follow the lower route beneath the deck, climb the public stair to the abutment and return. |
| [Re-entry](../../../agent/scripts/discovery-crown-of-the-ridge-reentry.jsonl) | Climb through the hall and back, teleport 2.5 km away, return and repeat. |

### Layout

The seed modulo three selects the composition.

| Seed | Composition | Skyline |
|---|---|---|
| 42 | One dominant summit over a dense downtown of eleven abutting core blocks | Ceremonial stone drums, spires and shaded terraces |
| 43 | Twin crowns with a smaller downtown and looser neighborhoods | Loom Gate on the first crown, Palm Court on the second |
| 44 | A long inhabited ridge lined with tower groups | Palm Court |

The [landform reader](richmond/src/settlement/crown_ridge/land.rs) finds the summit, a second peak, the saddle between them and sheltered low ground. The [core planner](richmond/src/settlement/crown_ridge/downtown.rs) then scores candidate cuts together with a ladder of level contour streets hanging from one abutment. Each composition prefers a different side of the crown and a different elevation for the crossing and the saddle market. The civic court sits on the brow facing the crossing, and the ravine below the crossing stays open.

[Outer growth](richmond/src/settlement/crown_ridge/outer.rs) adds tower groups, elevated viaducts, terraced quarters, contour lanes and frontage blocks. Density falls with distance from the centers, stepping from tenements through townhouses and East Ridge to orchard homes. Liminal pieces fill the remaining frontage last. A quarter without a walkable approach is dropped.

### Developments

Every [hillside development](developments/src/quarters/crown.rs) meets its low street at local −Z and its high street at local +Z. One layout drives the earthworks, the routes and the distant silhouette.

- **Through hall.** A shared hall with furnished floors and switchback stairs. The lower door opens on the low street and the upper door, two storeys higher, on the high street. An outdoor switchback climbs beside it.
- **Stair market.** The lane folds back beneath a footbridge, forks around an acute wedge and leaves through a covered joint.
- **Tower hill.** Four towers on plinths at three levels, joined by a central stair.
- **Saffron steps** and **cistern baths.** Merchant houses from the Saffron Exchange, and a cistern that receives the aqueduct.
- **Stepped frontage.** Tenements, townhouses, East Ridge and orchard homes reuse the River Hollow rooms and stairs.

The [crossing](developments/src/quarters/crown/works.rs) carries a high footway beside an aqueduct. A public stair climbs beneath the deck and a lower route follows the floor of the cut. Piers are phased so that route passes mid-arch. Streets, stairs, viaducts and the crossing are Connectivity cells with their own collision. Thin stair treads ride on smooth collision ramps.

### Limits

Closed infill volumes, the wedge at the market fork, the cistern drum, needle spires, minarets, roof crowns and the high arch between drums are decorative. Water in the aqueduct and baths is visual only. Residents keep to their own circuits and floors. Core rows are straight terraces on a fixed 7.6 m rise, and the direct stair from the crossing to the summit can be steep.

To export a plan of the Discovery site as JSON:

```sh
CROWN_SEED=42,43 CROWN_OUT=/tmp/crown cargo test --locked --release -p richmond export_plan -- --ignored --nocapture
```
