# Overhang

[Walk it](#walk-it) · [Floor plans](#floor-plans) · [Inside](#inside) · [Rendering](#rendering) · [Checks](#checks)

Overhang puts a freight lane at the bottom of a six-storey city. Look up from the entrance. The pale offices above the gate project from opposite sides of the street. Inside the uppermost one, a surveyor can look past a relief model and down at the roof of the next building.

[![Seed 73. Two projecting survey rooms above the entrance](73-rise.webp)](73-rise.webp)

## Iron Hall and Overhang

Iron Hall and Overhang are separate developments. Choose `QuarterKind::IronHall` for the low trading hall or `QuarterKind::Bourse` for Overhang. Both work with the same site planner and seed. Camera positions differ to fit each building.

| Iron Hall | Overhang · 73 |
|---|---|
| [![The old market roof](../final/frames/hall.webp)](../final/frames/hall.webp) | [![The two banks](73-hall.webp)](73-hall.webp) |
| [![The original trading aisle](../final/frames/nave.webp)](../final/frames/nave.webp) | [![Under the cantilevers](73-nave.webp)](73-nave.webp) |

## Two sites

The streets and stairs stay in place. The seed changes which bank carries the taller canopy, where the crossings land, which lots stay empty, how far the rooms project and what happens inside them. The highest front lot always holds a survey office. These captures keep the landscape on seed 73.

| View | 73 | 0 |
|---|---|---|
| Roofs | [![Roofs on 73](73-roofs.webp)](73-roofs.webp) | [![Roofs on 0](0-roofs.webp)](0-roofs.webp) |
| Outer stairs | [![Stair side on 73](73-cliff.webp)](73-cliff.webp) | [![Stair side on 0](0-cliff.webp)](0-cliff.webp) |
| Open bridge | [![Fourth street on 73](73-walk.webp)](73-walk.webp) | [![Fourth street on 0](0-walk.webp)](0-walk.webp) |
| Freight entrance | [![The approach on 73](73-rise.webp)](73-rise.webp) | [![The approach on 0](0-rise.webp)](0-rise.webp) |

## Floor plans

Seed 73, with the entrance at the bottom. Dashed lines trace public routes. Dark strips with pale treads mark stairs. The diagrams omit partitions, furniture and guardrails.

| Stairs · levels separated | Ground | Second street · 12.6 m | Highest street · 31.5 m |
|---|---|---|---|
| [![All streets, fourth level highlighted](Stack.svg)](Stack.svg) | [![Foundries and freight lane](Plan-0.svg)](Plan-0.svg) | [![Two ways across](Plan-2.svg)](Plan-2.svg) | [![Long survey office](Plan-5.svg)](Plan-5.svg) |

Start at either end of a bank and climb toward its central garden. Each of the five upper streets has a crossing through a dining room and a council room. At 12.6 and 25.2 metres you can cross on an open bridge and come back through the buildings. The other cantilevers end in curved lookout rooms. The longest projection in the survey was about 30.7 metres.

## Inside

| | |
|---|---|
| [![The freight entrance](73-fanlight.webp)](73-fanlight.webp) | [![Foundry presses](73-press.webp)](73-press.webp) |
| Freight lane | Foundry presses |
| [![Third level alongside the stairs](73-street.webp)](73-street.webp) | [![Council crossing](73-council.webp)](73-council.webp) |
| Third street | Through the council chamber |
| [![Inside the long survey office](73-office.webp)](73-office.webp) | [![The end of a survey office](73-bow.webp)](73-bow.webp) |
| Survey office | A relief table at the window |

## Walk it

```sh
cargo run -p maybraid-world-playground --example quarters -- OUT 73 --walk-overhang
```

Move with WASD. Turn and look with the arrow keys. **R** returns to the lane, **T** visits a stair, **L** the upper open bridge, **N** a survey office and **F** the top street.

[![Walking along the top street](73-high.webp)](73-high.webp)

Capture both developments on the same landscape with one command. Iron Hall also has `iron-fanlight` and `iron-sheds` views. The older `--iron-hall hall nave` command still produces the original filenames.

```sh
cargo run -p maybraid-world-playground --example quarters -- OUT 73 hall nave iron-hall iron-nave
```

For two Overhang seeds on that landscape, use the seed series.

```sh
cargo run -p maybraid-world-playground --example quarters -- OUT 73 --overhang-seeds=73,0 hall overhang-rise overhang-walk overhang-bow
```

## Rendering

The [plan](../../../maybraid/world/layers/urbanization/developments/src/quarters/bourse/plan.rs) fits in four bytes. A one-byte wing address identifies floor, lot and bank. The full shell and the walking index use additional memory. On supported devices the preview uses the district GPU catalog. The CPU keeps the base page and chooses up to six furnished wings by distance to the whole floor plate, including its tip. Vertical separation weighs 2.25 times as much as horizontal separation. A two-metre preference keeps nearby pages from swapping at a doorway.

The shell includes the sloping underside of each staircase. Treads use the 24 m circulation layer. Exterior trim uses the 96 m facade layer. The hall, workroom and fittings layers have 24, 16 and 12 m limits respectively, subject to room residency. Forty roof panels use five shared fabric profiles. The lower entrance shades have their own profiles.

In the seed 73 skyline view, sharing roof meshes and moving the treads into the circulation layer reduced template storage by 59% and draw commands by 25% compared with the first version of the same canopy. This comparison starts with the six-storey design.

| Skyline capture | Template bytes | Draw commands | Visible instances |
|---|---:|---:|---:|
| First canopy | 764,944 | 97 | 2,183 |
| Shared profiles and stair undersides | 312,848 | 73 | 1,996 |

[Buffer samples](Buffers.csv) come from the quarters preview on software Vulkan with low shadows. They record resident pages, upload bytes, instances and batches. They do not measure hardware frame time.

## Checks

Seeds 0 through 511 yielded 512 different sets of occupied lots and 215 arrangements of the five covered crossings. Each site has 25–30 furnished wings. The geometric survey walks the freight lane, both streets, all 20 stair flights in both directions, every crossing and each of the 14,581 furnished wings. A separate round trip uses the preview walker to go up and back from each end of each site, changing banks twice. The production physics controller remains untested.

```sh
MAYBRAID_OVERHANG_STRIDES=1 cargo test -p urbanization-developments --lib overhang_corpus -- --ignored --nocapture
cargo test -p maybraid-world-playground --example quarters overhang_walk_corpus -- --ignored
```

[Sites](Sites.csv) records the five crossing lots (0 at the rear, 3 at the entrance), wing count, shell instance count and the sum of the six largest furniture pages. The last field lists each wing as `address:length:radius:use`. Decode the address as `8 × floor + 2 × lot + bank`, with bank 0 on the left in the plans. Length ends at the bridge door or the start of a semicircular lookout. Measurements are in metres.
