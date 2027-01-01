# Saffron Exchange · Cross streets

On seed 73, take the second turn west under the indigo awning, before the fountain. The lane passes under a strip of shade and opens into the potters’ yard. Continue past the workbench, then turn south along the outer row. A shop with a second door leads back toward the vault.

[Street views](#street-views) · [Other seeds](#other-seeds) · [Survey](#survey) · [Watch roofs](Roofs.md)

## From the south causeway

| Earlier · 16 of 37 merchants | Revised · 37 of 37 merchants |
| --- | --- |
| [![Earlier seed 73 access](gate/routes-73.png)](gate/routes-73.png) | [![Revised seed 73 access](streets/routes-73.png)](streets/routes-73.png) |

Mint shows ground reachable from the causeway. Rose marks clear ground that the search could not reach. Dots sit inside shop entrances. White squares mark the wall stairs. The dashed lines show crossings above street level.

Indigo points to the potters, madder red to the dyers and jade to a shop with a back door. The paving strips match the cloth overhead.

Two lanes break through the middle of the market. The inner houses sit closer together in pairs, with narrower corner piers. The outer rows leave a clear approach to each orchard gate. The wall stairs now sit 40 cm closer to the ramparts. The palms now stand in the outer forecourts, clear of the stairs and canopies.

## Street views

| Potters’ yard | Dyers’ yard |
| --- | --- |
| [![Pottery and shaded workbench](streets/potters-yard.webp)](streets/potters-yard.webp) | [![Lengths of cloth over the wash basin](streets/dyers-yard.webp)](streets/dyers-yard.webp) |

The two courts occupy merchant plots. They keep trading at street level and give up the rooms above. Four other merchants turn their counters lengthwise and open a rear door. You can follow a woven runner between the counter and the stairs, then leave by another street.

| Through shop | Looking toward the vault |
| --- | --- |
| [![Side counter and second door](streets/through-shop.webp)](streets/through-shop.webp) | [![Cross street from the yard](streets/cross-street.webp)](streets/cross-street.webp) |

| Approach to the wall stairs | Under the vault |
| --- | --- |
| [![Wall stair](streets/stair-lane.webp)](streets/stair-lane.webp) | [![Vault](streets/bazaar.webp)](streets/bazaar.webp) |

[![The district from above](streets/town.webp)](streets/town.webp)

## Other seeds

| Seed 17 · 38 merchants, 79 levels | Seed 114 · 39 merchants, 86 levels |
| --- | --- |
| [![Seed 17](streets/routes-17.png)](streets/routes-17.png) | [![Seed 114](streets/routes-114.png)](streets/routes-114.png) |

On 17 the southern roof crossing sits at the last pair of houses. On 114 it moves one pair inward and the two yards exchange their north and south positions. The west side keeps its pottery trade. The east side keeps the dye works.

| Seed 0 · 38 merchants, 85 levels | Seed 73 · 37 merchants, 86 levels |
| --- | --- |
| [![Seed 0](streets/routes-0.png)](streets/routes-0.png) | [![Crossing on seed 73](streets/saffron-roof.webp)](streets/saffron-roof.webp) |

The six vaulted bays and both cross streets stay fixed. Each side chooses its own inner shortcut. Most upstairs rooms still share the same stair and return aisle. The watch roofs and landmark towers remain exterior details.

## Survey

The search starts on the south causeway and expands in four directions over supported ground. It includes the actual shop walls, stalls, planters and all ground-floor furniture. Every reported destination is inside a shop, at the foot of a stair or on a gate approach.

| Seeds 0–511 | Earlier | Revised |
| --- | ---: | ---: |
| Reachable merchant entrances | 8,195 / 19,381 | 19,381 / 19,381 |
| Layouts with all four wall stair approaches | 0 | 512 |
| Layouts with both orchard gates | 0 | 512 |
| Layouts with a continuous north–south route | 512 | 512 |
| Furnished levels | 42,866 | 41,439 |

[Per-seed results](streets/Access.csv) · [Street check](../../../maybraid/world/layers/urbanization/developments/src/quarters/bazaar/streets.rs) · [Local paths, stairs and crossings](../../../maybraid/world/layers/urbanization/developments/src/quarters/bazaar/checks.rs)

The maps sample a 6.25 cm grid for a 70 cm wide, 1.8 m tall walker with 19 cm step clearance. The regression check samples every 12.5 cm. Separate ground surveys at that spacing also reached all merchants with 90 cm and 110 cm widths. These are geometry checks. They do not simulate the player controller, crowds or dynamic obstacles.

Both circuits worked on all 512 seeds. From the south causeway, follow the vault to the courtyard turn, cross to the outer lane, walk to the opposite cross street and return through a shop. The survey constrained each leg to within 2 m of its axis so a blocked lane could not pass by taking a long detour. These routes use the cross streets at ±9 m and the outer lanes at ±28.6 m. Their lengths range from 159.25 to 159.75 m, including the return to the causeway. The markets vary more in what you find along the way than in how far you walk.

The merchant register stays at 960 bytes on this build. On seed 73 the shell uses 4,461 instances. Including the eight heaviest floors and lamps, the logical payload is 244,080 bytes. Across seeds 0–511 the peak was 5,177 resident instances with the cone, 5,125 with the disk and 5,171 with the gallery. All three stayed within 256 KiB for instances and lamps. The disk and gallery sweeps used the inlaid pavement. GPU buffers and templates are separate.

```sh
cargo test --locked -p urbanization-developments --lib shop_routes
cargo test --locked -p urbanization-developments --lib exchange_corpus -- --ignored --nocapture
MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56 \
MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy \
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/exchange 73 potters-yard dyers-yard through-shop cross-street stair-lane bazaar town saffron-roof
```

## Follow-up checklist

- [ ] Vary the upstairs plans. Compare room connections, stair positions and return aisles across houses with the same trade. The current differences are mostly furnishings.
- [ ] Vary the streets. Both courtyard loops currently measure 159.25–159.75 m. Try moving a junction or splitting a block, then repeat the [access survey](streets/Access.csv) to protect the gates and stairs.
- [ ] Review the cost of the open yards. They reduced furnished levels from 42,866 to 41,439 across 512 seeds. Try transferring upper rooms to adjoining plots while keeping daylight and clear passage through the yards.
- [ ] Walk the district with the actual player controller. Start with seeds 73 and 114, where the yards swap ends. Check the two circuits in both directions, the stair landings, the roof crossings and the orchard gates with furnishings loaded. Record any steps, snags or camera collisions that the geometry survey missed.
