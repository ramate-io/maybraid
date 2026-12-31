# A walk through Black Weir

[Route map](routes.png) · [Original skyline study](README.md) · [Proposed HCSG and GPU layers](LOD.md)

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

## Six ground floors

[![Ground-floor clearance by trade](floors.png)](floors.png)

The plans show a horizontal clearance estimate from the rendered meshes, sampled on a 3.3 cm grid. They share a stair core. The pump has a two-storey void, the market counter turns towards the hall, the inn opens directly onto the common room and the archive wraps its shelves around a reading desk.

## Scope and checks

This is an architectural study in the quarters example. The 32 furnished levels include repeated storage rooms and six top landings. Fourteen other towers and the crowns above the occupied levels remain shells. Machines and fittings are static.

The [route test](../../../maybraid/world/layers/urbanization/developments/src/quarters/weir/tests.rs) uses instance bounds and a 70 cm wide, 1.8 m tall clearance volume. It samples decks every 15 cm and checks individual tread centres on seeds 73 and 114. The test includes the five footbridges, three upper galleries, two lateral walks, stairs and workroom approaches. It excludes suspended runners and the separately generated palms. The example has no player-controller traversal test.

Run from the repository root to reproduce these captures.

```sh
MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low \
MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_SKY_PHASE=0.56 \
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/weir-walk 73 weir-avenue weir-entry weir-fish weir-stair weir-balcony \
  weir-pump weir-inspection weir-records weir-lookout weir-crossing weir-scales weir-dye weir-mess weir-berth
```
