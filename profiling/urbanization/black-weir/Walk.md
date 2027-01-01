# A walk through Black Weir

[Compare the generated districts](Seeds.md) · This page records the [earlier fixed plan](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/profiling/urbanization/black-weir/Walk.md).

[Twenty ground floors](#twenty-ground-floors) · [Walk the service streets](#behind-the-quays) · [Loading distances and GPU design](LOD.md) · [Original skyline study](README.md)

All twenty towers have street entrances, stairs and furnished rooms. The six buildings on the canal are the public face of a larger district. Behind each bank, a service street leads to seven more houses.

[![All twenty towers, three alleys per side and two high crossings behind the canal](streets.png)](streets.png)

## The canal

[![The canal after opening the towers](walk/avenue.webp)](walk/avenue.webp)

Six towers now meet the quays at street level. Three covered galleries cross above the water. On the second landing, the west side walk runs upstream from the market to the pump works. Across the water, its eastern counterpart runs downstream from the exchange to the inn.

[![One circuit through all six towers](routes.png)](routes.png)

## Enter at the market

The upper door leads to the exchange. For the longer route, turn off at the second landing and follow the outside rail to the pump works. Count the bronze slashes on the cloth behind the stairs, one at street level and one more for each storey above it.

| The market entrance | Fish counter |
| --- | --- |
| [![Entrance across the quay](walk/entry.webp)](walk/entry.webp) | [![The fish counter](walk/fish.webp)](walk/fish.webp) |
| [![Switchback stair](walk/stair.webp)](walk/stair.webp) | [![West side walk](walk/balcony.webp)](walk/balcony.webp) |
| The return flight | West side walk |

## The head of the canal

The two-storey pump chamber opens to an inspection walk on the first landing. At the top, a scale model of the canal gives the operators a view of the entire system. The archive opposite keeps the survey rolls.

| Pump works | Archive |
| --- | --- |
| [![Governor wheel](walk/pump.webp)](walk/pump.webp) | [![Survey rolls and files](walk/records.webp)](walk/records.webp) |
| [![View above the channel](walk/lookout.webp)](walk/lookout.webp) | [![Inside the crossing](walk/crossing.webp)](walk/crossing.webp) |
| From the highest gallery | Inside the middle gallery |

[![Inspection walk over the wheel](walk/inspection.webp)](walk/inspection.webp)

## Downstream

The exchange weighs cargo across from the market. Continue to the inn along the east side walk. There are berths a flight above its common table. The lowest gallery leads across to the dye house.

| Exchange | Dye house |
| --- | --- |
| [![Balance and ledger shelves](walk/scales.webp)](walk/scales.webp) | [![Dye vats and drying rack](walk/dye.webp)](walk/dye.webp) |
| [![Inn dining room](walk/mess.webp)](walk/mess.webp) | [![Screened sleeping berths](walk/berth.webp)](walk/berth.webp) |
| Inn dining room | Sleeping berths |

## Behind the quays

Follow the alley between the market and dye house. Turn upstream at the pottery, pass the weaving house and look up. Four flights above the street, the signal house and clockmaker share a bridge. Climb in one building and return down the other. The east bank has a matching route from the school to the survey office.

[![Service street on the west bank](walk/lane.webp)](walk/lane.webp)

| West bank | East bank |
| --- | --- |
| [![Signal house](walk/signal.webp)](walk/signal.webp) | [![Survey office](walk/survey.webp)](walk/survey.webp) |
| Signal house | Survey office |
| [![Clockmaker](walk/clock.webp)](walk/clock.webp) | [![School](walk/school.webp)](walk/school.webp) |
| Clockmaker | School |
| [![Foundry](walk/foundry.webp)](walk/foundry.webp) | [![Glassworks](walk/glass.webp)](walk/glass.webp) |
| Foundry | Glassworks |
| [![Joiner](walk/joiner.webp)](walk/joiner.webp) | [![Clinic](walk/clinic.webp)](walk/clinic.webp) |
| Joiner | Clinic |
| [![Weaving house](walk/loom.webp)](walk/loom.webp) | [![Bindery](walk/bindery.webp)](walk/bindery.webp) |
| Weaving house | Bindery |
| [![Pottery](walk/pottery.webp)](walk/pottery.webp) | [![Kitchen](walk/kitchen.webp)](walk/kitchen.webp) |
| Pottery | Kitchen |
| [![Tailor](walk/tailor.webp)](walk/tailor.webp) | [![Hostel](walk/hostel.webp)](walk/hostel.webp) |
| Tailor | Hostel |

## Twenty ground floors

[![The twenty entrances, stair cores and workrooms](twenty.png)](twenty.png)

The plans show a horizontal clearance estimate from the rendered meshes on a 3.3 cm grid. Each plan turns its own street to the bottom. The towers share a switchback stair. Ground floors vary between an open hall, a counter with a service aisle and a screened room with two ways around it. Secondary bays hold a waiting area, a teaching table or crates for delivery.

## Above the district

[![The skyline with no interior detail loaded](walk/skyline.webp)](walk/skyline.webp)

At this height all room detail has been released. The decks, portals and suspended textiles still read from above.

## Scope and checks

The 112 levels include the ground floors, upper landings and the inspection walk around the pump void. There are 20 ground-floor uses. Upper floors reuse workshop, storage, dining and sleeping arrangements. The pointed roof volumes above the occupied floors remain architectural caps. Machinery and fittings are static.

The [route test](https://github.com/ramate-io/maybraid/blob/7690680619d6488d3a97009588a8322f500ea930/maybraid/world/layers/urbanization/developments/src/quarters/weir/tests.rs) expands every storey for verification. It samples flat routes every 15 cm and checks 1,840 individual treads per seed with a 70 cm wide, 1.8 m tall clearance volume. Seeds 73 and 114 cover streets, doors, workroom approaches, landings, five footbridges, three canal galleries, two side walks and two upper crossings over the service streets. Suspended fabric and separately generated palms are excluded. A second test checks admission, retention, eviction and the presence of adjacent stair levels. Player-controller traversal remains untested.

The example [loads room detail by camera position](LOD.md). Its base has 3,356 instances. With any selection of 16 floors, it stays at or below 5,382 instances before culling. A full expansion would have 13,434. These counts exclude the separate palms.

Run from the repository root to reproduce the walkthrough.

```sh
MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low \
MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_SKY_PHASE=0.56 \
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/weir-walk 73 weir-avenue weir-entry weir-fish weir-stair weir-balcony \
  weir-pump weir-inspection weir-records weir-lookout weir-crossing \
  weir-scales weir-dye weir-mess weir-berth weir-lane weir-signal weir-survey \
  weir-clock weir-school weir-foundry weir-glass weir-joiner weir-clinic \
  weir-loom weir-bindery weir-pottery weir-kitchen weir-tailor weir-hostel weir-skyline
```
