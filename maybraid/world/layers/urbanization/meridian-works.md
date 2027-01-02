# Meridian Works

[Meridian Works](richmond/src/settlement/meridian_works.rs) is an opt-in large industrial settlement built for [#1797](https://github.com/ramate-io/maybraid/issues/1797). It shares the 1,960 m study reservation used by [Three Markets](settlements.md#three-markets), centered at X −9,720 and Z 18,680 on standard Discovery terrain. Set `MAYBRAID_MERIDIAN_WORKS` to a layout seed. Leave it unset for ordinary Discovery. If `MAYBRAID_THREE_MARKETS` is also set, Three Markets takes precedence.

## Replays

```sh
export MAYBRAID_SAVES="$(mktemp -d)" MAYBRAID_AGENT_EXCLUSIVE=1
export MAYBRAID_ASSETS="$PWD/maybraid/assets" MAYBRAID_SKY_PHASE=0.56
export MAYBRAID_MERIDIAN_WORKS=42 MAYBRAID_AGENT_DIAGNOSTICS=1 MAYBRAID_DISTRICT_LOG=1
cargo run --locked --release -p maybraid --bin maybraid -- \
  --agent-script maybraid/agent/scripts/discovery-meridian-works-shift.jsonl \
  --agent-events "$MAYBRAID_SAVES/events.jsonl" --agent-quit
```

Each script carries its own start position. For free play, pass the same coordinates to `--start-at`.

| Script | Seed | Start X, Z | Route |
|---|---:|---|---|
| [Shift](../../../agent/scripts/discovery-meridian-works-shift.jsonl) | 42 | −9772.52, 18624.73 | Workers' court, shift market, footbridge over the freight cut, assembly hall, inspection gallery, side gate, and back |
| [Freight](../../../agent/scripts/discovery-meridian-works-freight.jsonl) | 42 | −10044.52, 18556.73 | The Fold, down into the cutting, beneath both footbridges, up the incline and into the launch vault |
| [Loft and re-entry](../../../agent/scripts/discovery-meridian-works-loft.jsonl) | 42 | −9690.19, 18586.23 | Up to an upper room of a terrace house and back down, away to the outskirts, back, and across the market and bridge again |
| [Distributed](../../../agent/scripts/discovery-meridian-works-distributed.jsonl) | 7 | −9965.77, 18835.03 | The shift walk, out and back, on the distributed plan |

## Two plans

Even seeds build a dense **spine**. Odd seeds build a **distributed** city. The [layout](richmond/src/settlement/meridian_works/layout.rs) first surveys the ground and picks one of several placements whose core needs modest earthwork and whose launch corridor does not face high ground.

- **Spine.** One level terrace carries a long freight cutting from the vault to The Fold. Halls, yards and an interchange line the industrial side, closed by a boundary wall. On the other side, terraces, courts, a shift market, an Iron Hall and a Bourse abut along one tight street, with offices behind. Further on, an older district bends the grid, forks around an old foundry and meets the second footbridge obliquely.
- **Distributed.** The vault keeps a shorter cutting. An old trade center on its own terrace gathers the Bourse, Iron Hall and offices around the foundry fork. The Fold and up to three smaller works stand apart on separate yards, each with its own housing.

In both plans a 110 m wide launch corridor runs clear from the rear of the vault to the edge of the reservation. Streets leave the core, hold the terrace level for the first block where the ground allows, and then follow the ground at grades up to 13%. Building heights fall and gaps widen with distance from the centers, passing through workshops, allotments and parks to garden suburbs and cottages.

## Infrastructure

- The **freight cut** is 14 m wide and 4.5 m deep, with ramps at both ends.
- Two **footbridges** cross it 2.7 m above the banks, leaving more than 6 m of clearance.
- A **supply arcade** falls from a reservoir, sited for height and nearness to water, to a quench house. Its last span crosses the cutting above the main footbridge. Piers avoid streets, the cutting and the quays.
- This city's copy of the vault opens a freight gate in its front parapet. Vaults elsewhere in Discovery are unchanged.

Streets, the cutting, bridges, the arcade, the reservoir, the wall and terrace paving are Connectivity cells owned by the settlement.

## Developments

The [works kit](developments/src/quarters/works.rs) adds reusable developments under `Housing::Works`.

| Development | Footprint | Access |
|---|---|---|
| Assembly hall, repair hall | 52 × 80 m, 48 × 60 m | Workers' door, side gate and rear loading doors; galleries on both walls joined across the front |
| Interchange | 48 × 56 m | Through concourse and a raised crossing with fixed stairs |
| Freight yard | 48 × 60 m | Open through track |
| Workers' terrace | 48 × 48 m | 18 attached houses, each with a rear door; offset passages |
| Workers' court | 48 × 48 m | 16 houses around a wash court open on four sides |
| Shift market | 48 × 48 m | Covered stalls and mess tables |
| Offices | 48 × 48 m | Four Loom Gate towers with streamed floors |
| Workshops | 48 × 40 m | Shop doors in front, loading doors onto a rear yard |
| Old foundry, infill row, garden suburb, quench house | various | Through aisle, attached houses, paired or detached houses, forecourt |

Houses reuse the guarded switchback stairs, furnishings and room streaming of the Three Markets alleys. The planner fits full developments first, then smaller workshops and infill rows. A second rank of blocks can stand behind the street frontage, reached by a paved lane or through the passages of the block in front. Liminal lots furnish the ground that remains.

## Limits

- Cranes, hoists, lifts and wagons are static. There is no logistics simulation.
- Decorative or closed volumes include the rooms over terrace passages, the office sky bridge, clock and control towers, chimneys, the quench house tank and pump houses, ship hulls and the reservoir.
- Corner houses in a workers' court have no rear door.
- The core stands on level rectangular terraces. Where the ground falls away, their edges show as retaining faces.
- Residents keep to circuits inside one development.
- Detached cottages on Liminal lots are furnished and can be entered, but have no residents.

## Plan export

`MERIDIAN_EXPORT=/some/dir MERIDIAN_SEEDS=42,7 cargo test -p richmond export_plans -- --ignored --nocapture` writes each plan as JSON for drawing maps.
