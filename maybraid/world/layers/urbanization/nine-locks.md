# Nine Locks

[Nine Locks](richmond/src/settlement/nine_locks.rs) is an opt-in river city on the Discovery reach centered at X 14,373 and Z −7,574. It reserves the same 1,960 m square (3.84 km²) as [Three Markets](settlements.md#three-markets). Set `MAYBRAID_NINE_LOCKS` to a layout seed to build it. Leaving the variable unset keeps ordinary Discovery selection. Three Markets takes precedence when both variables are set, and an overlapping authored site suppresses either study.

## Walk it

```sh
export MAYBRAID_SAVES="$(mktemp -d)" MAYBRAID_AGENT_EXCLUSIVE=1
export MAYBRAID_ASSETS="$PWD/maybraid/assets" MAYBRAID_SKY_PHASE=0.56
export MAYBRAID_NINE_LOCKS=2 MAYBRAID_AGENT_DIAGNOSTICS=1 MAYBRAID_DISTRICT_LOG=1
cargo run --locked --release -p maybraid --bin maybraid -- \
  --start-at=14309.92,-7777.63 \
  --agent-script maybraid/agent/scripts/discovery-nine-locks.jsonl \
  --agent-events "$MAYBRAID_SAVES/events.jsonl" --agent-quit
```

Each replay waits for the nearby cells to stream in, then re-seats the player on the paving with one `teleport`. The terrain under quays and aprons lies below the deck, so a player who spawns before the deck has collision can end up beneath it.

- The [signature walk](../../../agent/scripts/discovery-nine-locks.jsonl) covers about 1.55 km. It leaves a dye mill on the Freight cut, follows the working quay past a warehouse, crosses the first inhabited bridge and the island, and steps into a waterside house. The second inhabited bridge leads to the Saffron Exchange. The return crosses Black Weir’s downstream footbridge, passes beneath the raised feeder and loops back through the freight yards.
- The [feeder replay](../../../agent/scripts/discovery-nine-locks-feeder.jsonl) starts at `--start-at=14556.555,-7550.856`. It climbs the south stair to the upper towpath, walks 50 m over the cross road, comes back down and passes under the same arch in both directions. Player Y rises from about 525.7 to 535.3 m.
- The [loft replay](../../../agent/scripts/discovery-nine-locks-loft.jsonl) starts at `--start-at=14692.94,-7254.26`. It enters a merchant house from the Forebay quay, climbs the switchback stair to the loft and returns to the quay. Player Y rises from about 529.3 to 532.1 m.
- The [re-entry replay](../../../agent/scripts/discovery-nine-locks-reentry.jsonl) starts at `--start-at=14383.12,-7517.65` on the island. It enters a merchant house, teleports 1.3 km away so the nearby cells unload, returns and enters again. The district log shows each block admitted a second time with the same seed and part count.

For the long riverfront, set `MAYBRAID_NINE_LOCKS=3` and start at `--start-at=14268.58,-7793.59`, beside the dye mill on the Wheel basin. The replays above are recorded for seed 2.

## How the city is planned

The [planner](richmond/src/settlement/nine_locks/plan.rs) traces the natural channel from the water surface exposed by `SiteGround::water_surface_at`. It seats Black Weir where the engineered reach follows the river most closely. Crossings that are too wide or narrow, too steep, too close to the end of the traced reach, or lack buildable landings on both banks are rejected.

Even seeds build a tight island-and-basin city. Below the weir the Grand basin splits into the Mercers’ cut and the Freight cut around a 96 m wide island, and the two rejoin in the Lower basin. Odd seeds build a long riverfront. One bank carries the Long quay, the exchange and Orra, while the other holds scattered mills, homes and reed beds. The seed also moves the weir along the valley, picks the leading bank, chooses a Bourse or the Saffron Exchange, and varies bridge positions, lock spacing and the secondary centers.

Water fixes every level. The lowest pound meets the natural river. The core is impounded so that its quays sit near the surrounding banks, and a higher terrace upstream raises the head held by the weir. On seed 2 the weir holds 3.6 m and the downstream lock drops 2.4 m. The abandoned natural channel inside the built reach is filled in, and a grid of flattened tiles holds the ground around every pound just below its quay.

The [core](richmond/src/settlement/nine_locks/core.rs) places the fixed relationships first:

- Black Weir spans the channel, with aprons and flank roads joining its two streets.
- A 324 m raised feeder runs along the working flank. An open intake leaves the forebay for a wheel house. The channel falls 1 m on its way to a flume and cascade over the Wheel basin. Three cross roads pass beneath its arches, and stairs at both ends reach the upper towpath.
- Orra stands on the civic bank. Its four races continue into a collector that runs along the weir’s edge to the tail race.
- The exchange fronts the commercial quay, one merchant court away from the landing of an inhabited bridge.

The [fabric fitter](richmond/src/settlement/nine_locks/fabric.rs) then grows streets inland from the bridge landings and fills the waterfront with whole developments, busiest banks first. Inland blocks follow along the streets. Storey counts fall and setbacks grow with distance from the centers. Only after that does the [fringe fitter](richmond/src/settlement/nine_locks/fringe.rs) fill leftover gaps with liminal plots.

## Kit

The [canal kit](developments/src/quarters/hollow/locks.rs) adds `Housing::Canal`, so its blocks use the existing skyline mesh, streaming radii, River Hollow stairs, furnished rooms and resident walks. Houses with an inland door always take the switchback stair, which leaves the rear wall clear.

| Form | What it holds |
|---|---|
| Frontage | Attached merchant houses that stretch to fill a measured gap. Each has a quay door, an inland door and one to four lofts. Wider runs include a covered passage. |
| Court | A merchant courtyard with offset gates, two ways around a pool and an upper gallery reached by an outdoor stair. |
| Bridgehead | Gatehouses on both sides of a bridge approach. |
| Warehouse | A storage hall with a mezzanine and an attached counting house. |
| Dye works | The original Dye Mill on its own race, with dyers’ cottages, vats and drying lines. The towpath detours through the yard. |
| Homes | Three detached waterside houses among gardens. |
| Mews | Three rows cut by a passage that turns at each lane. |
| Bridge shops | Shops standing on a bridge deck owned by the settlement. |

Pounds, locks, bridges, the feeder, aprons and street legs are `Connectivity::Waterworks` owned by the settlement. Nearby paving shares one cell. Reeds, jetties, wharves, drying greens, wash houses, gardens, keeper’s cottages and moorings are `MarketPlot::Margin` plots in Liminal cells.

## Tests

```sh
cargo test --locked -p urbanization-developments -p richmond --lib locks
NINE_LOCKS_DUMP=/tmp NINE_LOCKS_SEEDS=2,3 \
  cargo test --locked --release -p richmond --lib dump_plans -- --ignored --nocapture
```

The kit tests walk every route, door and stair in both directions. The planner tests cover both patterns on a synthetic valley and on the Discovery reach, rejected crossings, dry floors, determinism and the signature walk across the seams between separately owned cells. `dump_plans` writes the plan and walk as JSON.

## Known gaps

- The chosen reach falls only about 1 m across the reservation. Where the impounded head stands above the incoming river, a wheel house at the head wall lifts water into the summit pound. Similar wheels feed the raised feeder and the weir’s head race. The water is static geometry and the locks do not operate.
- The lantern stages above gatehouses, the rooms over covered passages, roof attics, keeper’s cottages and moored barges are scenery. The Dye Mill keeps its original shell.
- The island, the forebay and the feeder corridor are straight. Bends between pounds are simple mitred joints.
- Residents walk the lanes, passages, courts and warehouse halls. They do not enter the houses.
- Where the natural bank stands well above a quay, the graded terrace ends in a steep earth slope.
- The city exists only on this one reserved reach. Its streets end inside the reservation.
- Orra’s races join the weir’s tail race below the spillway. They are not fed from the summit pound.
- Inland streets stop taking developments at 180 in the dense plan and 120 in the riverfront plan.
