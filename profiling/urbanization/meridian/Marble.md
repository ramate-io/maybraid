# Meridian · The white vault

**[Current review · Enter the marble wings, visit the outdoor amphitheatre and compare the hangar](Works.md)**

The images and counts below document an earlier version.

**[See the long arch, expanded park and wing interiors](Long.md)**

The current generator stores its seed and vault choice in eight bytes.

[![The white vault from the approach](marble-rise.webp)](marble-rise.webp)

The marble barrel rises **114 m above the deck**. Its 120 m span reaches over the six berth roofs. The gallery is still 5.04 m high. Find the courier above the customs houses to judge the height of the opening.

## Same port, two vaults

Both runs use seed 73, the same valley, the same light and the same cameras. Select a frame to see it at full resolution.

| [Ochre](README.md) · 58 m | White marble · 114 m |
| --- | --- |
| [![Ochre vault from the valley](ochre-valley.webp)](ochre-valley.webp) | [![Marble vault from the valley](marble-valley.webp)](marble-valley.webp) |
| [![Ochre across the bridge](ochre-rise.webp)](ochre-rise.webp) | [![Marble across the bridge](marble-rise.webp)](marble-rise.webp) |
| [![Below the ochre arch](span.webp)](span.webp) | [![Below the marble arch](marble-span.webp)](marble-span.webp) |
| [![The ochre gate](meridian-face.webp)](meridian-face.webp) | [![Side arches over the slips](marble-face.webp)](marble-face.webp) |

## Waiting garden

[![Seats around the water](marble-garden.webp)](marble-garden.webp)

A narrow path curves between the reflecting pool and a 46 cm high stone seat. Three orchard trees rise behind the seat. The garden fits between the two most widely spaced transverse streets, so the path has a way out at either end. On seed 73 the garden sits 25 m behind the site origin. On seed 114 it moves another 2.5 m back.

| From the seat | From the gallery |
| --- | --- |
| [![Looking along the water](marble-bench.webp)](marble-bench.webp) | [![Looking down from the gallery](marble-terrace.webp)](marble-terrace.webp) |

[![Looking into the crown](marble-sun.webp)](marble-sun.webp)

## Circulation and cost

Both short vaults share the same plan and one-byte floor addresses. Changing the vault leaves the ships, staircases and all 16 rooms in place. The five pairs of narrow daylight slots are openings in the shell. The sun uses existing metal and luminous finishes.

The 512-seed survey follows both entrances to the garden and the path between the pool and the seat, along with the [port routes](README.md#routes-and-cost). The clearance probe tests the curved edges and the tree planters. It excludes foliage and the detailed ship skins. Player-controller traversal and hardware frame times remain unverified.

Compared with the [ochre survey](Survey.csv), each seed adds 129 opaque instances, including 105 reeds in the garden. Each reed uses the existing tapered mesh with two resolutions. The bed drops out beyond the 24 m path detail range. The three orchard trees use the vegetation renderer. On seed 73 the base grows from 5,728 to 5,857 instances, about 2.3%. The largest base plus six furnished floors in the marble survey is 6,397 instances.

The renderer counted these triangles for the opaque district geometry on seed 73. The counts exclude trees, terrain and transparent canopies. A part can draw into several shadow cascades. See the [marble](MarbleBuffers.csv) and [ochre](Buffers.csv) captures for individual views.

| View | Ochre camera | Marble camera | Ochre shadow | Marble shadow |
| --- | ---: | ---: | ---: | ---: |
| Bridge | 162,720 | 155,744 | 213,520 | 208,088 |
| Gate | 181,740 | 134,080 | 201,172 | 153,276 |
| Observation walk | 85,296 | 71,696 | 224,752 | 211,180 |
| Garden | — | 39,044 | — | 219,480 |
| Seat | — | 91,280 | — | 212,748 |

### Reproduce

```sh
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy
export MAYBRAID_SKY_PHASE=0.56 MAYBRAID_QUARTER_AUDIT=1
cargo run --locked -p maybraid-world-playground --example quarters -- out/marble 73 --marble-vault \
  meridian-garden meridian-bench meridian-terrace span meridian-valley meridian-rise \
  meridian-face meridian-sun meridian-watch port meridian-approach meridian-portal flight
cargo run --locked -p maybraid-world-playground --example quarters -- out/ochre 73 \
  --ochre-vault meridian-valley meridian-rise meridian-sun span meridian-face flight
cargo test --locked -p urbanization-developments --lib meridian_short_corpus -- --ignored --nocapture
```
