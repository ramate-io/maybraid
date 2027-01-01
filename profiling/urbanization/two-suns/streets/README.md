# Court of the Two Suns · Streets

[Earlier plans and the interior walk](../README.md) · [Street generator](../../../../maybraid/world/layers/urbanization/developments/src/quarters/sanctuary/streets.rs) · [Route tests](../../../../maybraid/world/layers/urbanization/developments/src/quarters/sanctuary/checks.rs)

Start with **73 and 17**. Each has 21 homes and four gardens. On 73, turn left from the procession and follow the wall behind the shops. A second way out opens between two facing rows. On 17, turn right and the shops continue along a single long lane. Seed 7 brings that transverse court closer to the gate.

## From above

| 73 · Upper market | 17 · Long lane | 7 · Lower market |
| --- | --- | --- |
| [![Seed 73 map](map-73.png)](map-73.png) | [![Seed 17 map](map-17.png)](map-17.png) | [![Seed 7 map](map-7.png)](map-7.png) |
| [![Seed 73 overhead](73-plan.webp)](73-plan.webp) | [![Seed 17 overhead](17-plan.webp)](17-plan.webp) | [![Seed 7 overhead](7-plan.webp)](7-plan.webp) |

The gate is at the bottom. Gold traces the procession and teal marks the lanes. Green plots are gardens. Rust, ochre and plum indicate meals, scrolls and cloth. Pale bars show doors and circles indicate domed roofs. The maps use generated coordinates for the streets and plots. Monuments, tunnel entrances and gate connections are schematic.

## On foot

| 73 · 21 homes | 17 · 21 homes | 7 · 23 homes |
| --- | --- | --- |
| [![Upper court](73-lane.webp)](73-lane.webp) | [![Long lane](17-lane.webp)](17-lane.webp) | [![Lower court](7-lane.webp)](7-lane.webp) |
| [![Upper market crossing](73-cross.webp)](73-cross.webp) | [![Long lane crossing](17-cross.webp)](17-cross.webp) | [![Lower market crossing](7-cross.webp)](7-cross.webp) |
| [![Seed 73 skyline](73-summit.webp)](73-summit.webp) | [![Seed 17 skyline](17-summit.webp)](17-summit.webp) | [![Seed 7 skyline](7-summit.webp)](7-summit.webp) |

The captures hold the copper vanes constant. The overhead view keeps the same camera. The walking views follow the generated streets and the skyline camera follows the hall side.

## How the plan changes

The seed places the gate, stair and mountain on one axis and sets the hall on the other side. The hall can sit up to 4.8 metres farther back. Its plaza and the southern shops move with it. A passage between the shops connects the rear lane to the rosette. At the northern shrine, the last shops can turn the corner or keep going along the wall.

The market splits at a cross street. Either the deeper block turns through 90 degrees and gets an outside lane, or both stretches continue lengthwise. Only after these choices does the generator divide the frontages and place doors, gardens and workrooms. The square enclosure, direct ceremonial climb and interior circulation of the mountain stay recognizable across seeds.

## Try a seed

```sh
cargo run --locked -p maybraid-world-playground --example quarters -- WALK 73 --walk-suns --suns=vanes
cargo run --locked -p maybraid-world-playground --example quarters -- REVIEW 17 --suns=vanes sun-plan sun-lane sun-cross summit
```

Use **M** for the market, **P** for the cross street, **G** for a garden, **N** for a home and **R** to return to the gate. Remove the crown override for the seed's own choice.

## Checks

Seeds 0–511 produced 19–27 homes and four gardens each. All twelve combinations of gate side, market direction and shrine-side street occurred. The roof and garden check uses plot bounds. The longer check builds each complete precinct, alternating domes and vanes. It follows connected street segments from the gate, samples the finished surfaces and checks the walk into each garden and through each workshop to its sleeping room and back. It covered 11,635 homes and 2,048 gardens.

```sh
cargo test --locked -p urbanization-developments quarters::sanctuary
cargo test --locked -p urbanization-developments settlement_corpus -- --ignored --nocapture
cargo test --locked -p maybraid-world-playground --example quarters two_suns_returns
```

These are geometric checks in the quarters playground. Production player physics, terrain integration and GPU timings remain unverified.
