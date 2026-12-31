# Saffron Exchange · Watch roofs

[Latest street survey and courtyard views](Streets.md) · The route maps below record the layout before the cross streets were built.

The cone rises clear of the battlements. Twelve brass seams run from the glazed tiles up to a narrow point. A copper eave casts a band of shade across the original round towers.

## From the causeway

Seed 73, same cameras and afternoon light. Open any frame for a closer look.

| Original cone | Glazed cone · default |
| --- | --- |
| [![Causeway · old cone](gate/causeway-before.webp)](gate/causeway-before.webp) | [![Causeway · new cone](gate/causeway-cone.webp)](gate/causeway-cone.webp) |
| [![Threshold · old cone](gate/customs-before.webp)](gate/customs-before.webp) | [![Threshold · new cone](gate/customs-cone.webp)](gate/customs-cone.webp) |

## Three gate styles

The cone and disk share the heavy stone drums and straight lintel. The arched gate has its own watch galleries. All three keep the same merchants, paving choices and north passage.

| Glazed cone | Open disk | Arched gallery |
| --- | --- | --- |
| [![Causeway · glazed cone](gate/causeway-cone.webp)](gate/causeway-cone.webp) | [![Causeway · open disk](gate/causeway-round.webp)](gate/causeway-round.webp) | [![Causeway · arched gallery](gate/causeway.webp)](gate/causeway.webp) |
| [![Threshold · glazed cone](gate/customs-cone.webp)](gate/customs-cone.webp) | [![Threshold · open disk](gate/customs-round.webp)](gate/customs-round.webp) | [![Threshold · arched gallery](gate/customs.webp)](gate/customs.webp) |
| [![Roof detail · glazed cone](gate/watch-roof-cone.webp)](gate/watch-roof-cone.webp) | [![Roof detail · open disk](gate/watch-roof-round.webp)](gate/watch-roof-round.webp) | [![Roof detail · arched gallery](gate/watch-roof.webp)](gate/watch-roof.webp) |
| [![Skyline · glazed cone](gate/town-cone.webp)](gate/town-cone.webp) | [![Skyline · open disk](gate/town-round.webp)](gate/town-round.webp) | [![Skyline · arched gallery](gate/town.webp)](gate/town.webp) |

## North approach

![From the causeway through the north lantern toward the fountain](gate/north-cone.webp)

## Routes and repetition

**The central market works. The outer lanes need another pass.** A detour through one of four bridge houses takes you upstairs, over the awnings and down through a second shop. Elsewhere the same left-hand stair usually brings you back to the door you entered.

| Seed 73 · 37 houses, 87 floors | Seed 17 · 38 houses, 82 floors |
| --- | --- |
| [![Street access on seed 73](gate/routes-73.png)](gate/routes-73.png) | [![Street access on seed 17](gate/routes-17.png)](gate/routes-17.png) |

Mint shows ground reachable from the south gate. Rose shows clear ground that the search could not reach. Each dot sits just inside a shop. Dashed lines show the two overhead crossings. The white squares sit at the wall stairs.

### Where the route breaks

On both maps the market leads to the fountain and through the north tower. The staggered gaps in the stalls stop at a dense row of shop walls and broad corner piers. At the ends, the wall stairs take up much of the gap behind the last shops.

The [shop tests](../../../maybraid/world/layers/urbanization/developments/src/quarters/bazaar/checks.rs) start outside each door and check local paths, stairs, landings and crossings. A separate street survey started on the south causeway. It reached the north gate on all 512 seeds. It found 16 of 37–39 shop entrances on 511 seeds and 19 of 37 on seed 505.

The survey samples a 6.25 cm grid with four-way movement, a 70 cm wide, 1.8 m tall walker and 19 cm step clearance. It includes ground-floor furnishings, oriented walls, circular bounds for drums and conservative bounds for detail. It checks level ground only. A narrow gap may be missed. The figures are estimates of street access, pending a controller walkthrough.

### What changes with the seed

Seeds 73 and 17 share the same stall gaps. The southern crossing moves one bay and one garden becomes a house. Seeds 0–511 cover all 24 combinations of three stall-gap positions, two bridge positions and four garden arrangements. Frontage widths, angles, heights and goods vary within them. Five shop uses and four upstairs uses share one basic plan. The gate lookouts and landmark towers remain exterior scenery.

### A test for the next iteration

| Seed 73 · built layout | Same map with two hypothetical cross streets |
| --- | --- |
| [![Current layout](gate/routes-73.png)](gate/routes-73.png) | [![Two cross streets in the street survey only](gate/lanes-73.png)](gate/lanes-73.png) |

On a copy of the clearance map I cleared two east–west strips, each 2 m wide, running 30 m to either side of the market at 9 m north and south of center. This overrides walls, stalls and other obstacles along those lines. It tests the value of a connection before designing the buildings around it.

On seed 73, reachable shops went from 16 to 37. Across the sweep, the search reached every shop on 494 of 512 seeds and both side gates on all 512. Access to the wall stairs still needs a separate fix.

I would reserve the paths before placing lots, line one with stalls and take the other through a working courtyard. Let a few houses open onto both routes. The experiment leaves the generated streets and buildings unchanged.

## Choosing a gate

The quarters example defaults to the glazed cone. Add `--disk-gate` for the bronze disk or `--gallery-gate` for the arch. All three accept `--inlaid` for the brass-edged road.

In code, pass `ExchangeGate::Cone`, `ExchangeGate::Round` (disk) or `ExchangeGate::Gallery` to `Quarter::exchange_with_gate(seed, paving, gate)`.

```sh
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56
export MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/cone 73 causeway customs watch-roof town north-passage
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/disk 73 --disk-gate causeway customs watch-roof town
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/gallery 73 --gallery-gate causeway customs watch-roof town
```

[Street survey by seed](StreetSurvey.csv) · [Earlier gate and paving comparison](Gate.md) · [Merchant houses](README.md)
