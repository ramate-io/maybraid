# River Hollow · Shepherds’ lodges

[One boulder house](../stone/README.md) · [Quay and spring house](../water/README.md) · [Earlier bridge market](../README.md)

The street, stairs and door locations stay fixed between columns. Both sides use seed 73 on the same inland Discovery hillside. Select a frame for the full image.

| Vaulted shops | Mixed street |
| --- | --- |
| [![Original shop at the shelter plot](old-shelter.webp)](old-shelter.webp) | [![Short gable and rock ledge](shelter.webp)](shelter.webp) |
| [![Original shop at the lodge plot](old-lodge.webp)](old-lodge.webp) | [![Tall glazed gable](lodge.webp)](lodge.webp) |
| [![Earlier skyline](old-rock-roofs.webp)](old-rock-roofs.webp) | [![Lodges among the vaults](rock-roofs.webp)](rock-roofs.webp) |

## At the threshold

The large stones sit in the load-bearing walls. The cobbles below the counters and loft sills are roughly half that size. The two courses use the same parallax occlusion shader, with a 35.5 cm or 19.1 cm spacing parameter. The round faces, joints and shifts in pigment follow the same stone boundaries. Relief fades with distance and screen resolution.

| Earlier | River rock |
| --- | --- |
| [![Vaulted shop entrance](old-cleft.webp)](old-cleft.webp) | [![Stone shoulder at the shelter entrance](cleft.webp)](cleft.webp) |
| [![Counter and window](old-stonework.webp)](old-stonework.webp) | [![Two scales of river stone around the counter](stonework.webp)](stonework.webp) |

## Above the street

On the exposed lodges, bronze ribs divide a tall window under a slate roof. The sheltered houses have a lower roof between two stone shoulders. The outcrops use the shared 120-triangle ledge mesh with continuous bands of sediment. The buildings suggest rooms set into rock without requiring a terrain cut.

| Earlier | New |
| --- | --- |
| [![Upper storey before the ledge](old-overlook.webp)](old-overlook.webp) | [![Gable beneath the ledge](overlook.webp)](overlook.webp) |
| [![Upper storey before the pitched roof](old-gable.webp)](old-gable.webp) | [![Ridge and eaves](gable.webp)](gable.webp) |

| Shelter loft | Lodge loft |
| --- | --- |
| [![Looking toward the shelter window](shelter-room.webp)](shelter-room.webp) | [![Looking toward the lodge window](lodge-room.webp)](lodge-room.webp) |

[![Street beside the shelter](rock-lane.webp)](rock-lane.webp)

## How much changes

Only houses without an upstairs bridge are eligible. A seeded choice assigns a lodge to about half of those plots. Both forms reuse the furnished workshop and loft, two flights of stairs and any rear deck or alley. The comparison keeps the same room catalog and six-room furnishing limit.

| Seed 73 | Vaulted shops | Pitched lodges | Rock shelters |
| --- | ---: | ---: | ---: |
| Inland | 25 | 6 | 8 |
| Riverbank | 24 | 4 | 2 |

These counts come from replaying the terrain samples. The inland capture produced 7,519 base instances, down from 7,626 in the earlier version. This count excludes streamed furnishings and does not measure shader cost. Both 512-seed route tests passed with the new buildings and their rock clearance volumes. The route tests use the study’s geometric walker. Production physics and GPU costs remain unmeasured.

```sh
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 73 hollow shelter lodge stonework rock-roofs
cargo run --locked -p maybraid-world-playground --example quarters -- OLD 73 hollow-water shelter lodge stonework rock-roofs
cargo run --locked -p maybraid-world-playground --example quarters -- BANK 73 hollow-bank
cargo run --locked -p maybraid-world-playground --example quarters -- WALK 73 --walk-hollow
```
