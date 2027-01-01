# River Hollow · Two waterlines

[Next pass · River-rock walls and shepherds’ lodges](../lodges/README.md)

Walk through the last pair of shops and you’ll find a second street beneath them. On a river, the arches open onto a working inlet. Inland, rain cloths gather above a dipping well. The two sites below use seed 73 on different Discovery terrain.

| River quay | Inland spring house |
| --- | --- |
| [![The end of the market over the river](wet-portrait.webp)](wet-portrait.webp) | [![The same pair of shops on a dry slope](dry-portrait.webp)](dry-portrait.webp) |
| [![Open water under the arches](wet-water-gate.webp)](wet-water-gate.webp) | [![The dipping vessel and lined shaft](dry-water-gate.webp)](dry-water-gate.webp) |

## The lower street

![Walking routes between the two streets](routes.svg)

Descend either outside stair, 3.6 metres below the shops. Cross in front of the intake or take the longer way home. The kitchen aisle leads to a bench behind the sluice. Follow it past the barrel store and come out at the opposite stair. Both shops above have a furnished work floor, a stair and a sleeping loft. A covered bridge connects the loft doors.

| Along the water | Inside the spring house |
| --- | --- |
| [![The front walk at the river](wet-low-street.webp)](wet-low-street.webp) | [![The sheltered walk around the basin](dry-low-street.webp)](dry-low-street.webp) |
| [![Kitchen under the quay arches](wet-quay-kitchen.webp)](wet-quay-kitchen.webp) | [![Kitchen under the spring house](dry-quay-kitchen.webp)](dry-quay-kitchen.webp) |
| [![The loading arm and suspended basket](wet-hoist.webp)](wet-hoist.webp) | [![The seats behind the intake](dry-undercroft.webp)](dry-undercroft.webp) |

## How the site changes the plan

| Over the bank | Up to the spring house |
| --- | --- |
| [![Approach across the riverbank](wet-bank.webp)](wet-bank.webp) | [![The inland approach from the shop streets](dry-bank.webp)](dry-bank.webp) |
| [![Arrival at the quay](wet-arrival.webp)](wet-arrival.webp) | [![Arrival at the spring house](dry-arrival.webp)](dry-arrival.webp) |

The original market still occupies a dry hillside. The extension looks out from the street junctions in 32 directions. It checks the shop walls, rear decks, shrine, ground profile and water levels. The approach can climb a natural bank before descending to the landing.

* **River.** The planner looks for open water at the intake, across the landing and at both possible pier ends. The lower walk sits 0.88 to 1.4 metres above the measured surface. One or two piers extend from the work bays.
* **Inland.** A shallow basin and a darker lined shaft sit inside the raised masonry. The screened intake implies a buried stream. The basin uses the existing pool material. The passage behind it is walkable, and the terrain remains intact.
* **Limited space.** If neither layout fits, the [earlier bridge market](../README.md) stands alone.

The seed also changes the chosen approach, kitchen side, shop depths and setback, bridge cloth and pier length. The two stairs and the rear passage stay in the same relationship. The added shops use ordinary River Hollow room addresses and the existing six-room furnishing limit.

## Inspect the sites

```sh
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 73 hollow-bank
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 73 hollow-water
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 73 hollow-bridges
```

Use `--walk-bank` or `--walk-hollow` in place of the final argument for first-person inspection. **B** goes to the approach, **G** to the stair landing, **K** to the kitchen and **M** to the water gate.

```sh
cargo test --locked -p urbanization-developments --lib hollow_corpus -- --ignored --nocapture
cargo test --locked -p urbanization-developments --lib hollow_bank_corpus -- --ignored --nocapture
cargo test --locked -p maybraid-world-playground --example quarters hollow_walk
```

Both 512-seed route sweeps passed on the test slope and the simulated bank. The route probes use a 68 cm wide walker, a 20 cm step limit and 1.81 metres of headroom. The playground walker uses the same geometric index. Production physics, runtime placement outside the study and GPU timings remain unverified.
