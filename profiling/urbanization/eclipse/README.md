# Eclipse · The open crown

[Newer study · five floor plans, the lower walk and the spire crossings](plans/README.md)

The best place to see the eclipse is halfway up the stairs. The dark disk hangs in front of the bright one, so the crescent changes width as you walk. At the top, look past the hanging points of gold to see the sky through the crown.

[![The approach from the bridge](rise.webp)](rise.webp)

[Four comparisons](#four-comparisons) · [Walk the gallery](#walk-the-gallery) · [The outer courts](#the-outer-courts) · [Change the seed](#change-the-seed) · [Try it](#try-it) · [Checks and cost](#checks-and-cost)

## Four comparisons

Same site, seed 73, sun, lens and camera position in each pair. The left column uses [the preceding revision](https://github.com/ramate-io/maybraid/tree/92a5a0860ada5f4b110982a1f052d8692622ba01). Select any frame for the full image.

| Precinct · before | Precinct · open crown |
|---|---|
| [![Precinct · before](old-eclipse.webp)](old-eclipse.webp) | [![Precinct · open crown](eclipse.webp)](eclipse.webp) |

The globe is still laid piece by piece. Its 32 courses step down from 96 tiles around the belly to 48 at the crown. Raised seams in copper and brass break up the glazed greens. The same colours pick out the recesses of the arch and run in narrow bands along the floor.

| From the bridge · before | From the bridge · open crown |
|---|---|
| [![From the bridge · before](old-relic.webp)](old-relic.webp) | [![From the bridge · open crown](relic.webp)](relic.webp) |

| Threshold · before | Threshold · open crown |
|---|---|
| [![Threshold · before](old-portal.webp)](old-portal.webp) | [![Threshold · open crown](portal.webp)](portal.webp) |

| Nave · before | Nave · open crown |
|---|---|
| [![Nave · before](old-apse.webp)](old-apse.webp) | [![Nave · open crown](apse.webp)](apse.webp) |

| Glaze and raised seams | Inlay in the bridge deck |
|---|---|
| [![Glaze and raised seams](loom.webp)](loom.webp) | [![Inlay in the bridge deck](bridge.webp)](bridge.webp) |

## Walk the gallery

Follow the floor bands to the pool. Overlapping enamel panels give the brass reeds a dark backdrop. Look up through the well in the gallery to find the suspended disks.

[![The pool and the suspended crescent](nave.webp)](nave.webp)

| Brass reeds and enamel panels | The precinct and bridge |
|---|---|
| [![Brass reeds and enamel panels](mirror.webp)](mirror.webp) | [![The precinct and bridge](lake.webp)](lake.webp) |

| First flight | Near the landing |
|---|---|
| [![First flight](steps.webp)](steps.webp) | [![Near the landing](stair.webp)](stair.webp) |

Two curved flights of 54 steps each rise 9.72 m. Cross behind the crescent for the return stair, or follow the inner rail all the way around. The outer stair walls double as the sides of the streets below.

| From the front of the gallery | Looking across the sphere |
|---|---|
| [![From the front of the gallery](crescent.webp)](crescent.webp) | [![Looking across the sphere](sky.webp)](sky.webp) |

| The opening overhead | Back toward the entrance |
|---|---|
| [![The opening overhead](eye.webp)](eye.webp) | [![Back toward the entrance](return.webp)](return.webp) |

## The outer courts

Go around the split columns and under either flight. The street opens between an archive and a dining hall. Cross a room to the planted path, follow it toward the back of the site and return through the opposite hall.

| Under the stair | The cross street |
|---|---|
| [![Under the stair](passage.webp)](passage.webp) | [![The cross street](court.webp)](court.webp) |

| Inside the west archive | On the garden path |
|---|---|
| [![Inside the west archive](library.webp)](library.webp) | [![On the garden path](garden.webp)](garden.webp) |

## Change the seed

The bridge, nave and stair positions are fixed. The two wings vary their setbacks and the spacing of the halls. The archives and dining rooms trade places. Each rear court can hold a sheltered pool or a potter’s kiln. The spire heights, crescent orientation and rhythm of the mosaic vary too.

Gold shows the gallery and stairs. Blue traces the paths below them. Room centres come from the generator, with schematic circulation and shortened bridges.

| 73 · two pools | 114 · two kilns |
|---|---|
| [![Pool layout](Plan73.svg)](Plan73.svg) | [![Kiln layout](Plan114.svg)](Plan114.svg) |

| 73 · two pools | 114 · two kilns |
|---|---|
| [![73 · two pools](map.webp)](map.webp) | [![114 · two kilns](114-map.webp)](114-map.webp) |

| The west kiln and sample tables | The other face of the crescent |
|---|---|
| [![The west kiln and sample tables](114-west-kiln.webp)](114-west-kiln.webp) | [![The other face of the crescent](114-crescent.webp)](114-crescent.webp) |

| 114 · eight folds | 114 · looking across the street |
|---|---|
| [![114 · eight folds](114-rise.webp)](114-rise.webp) | [![114 · looking across the street](114-court.webp)](114-court.webp) |

[![Seed 114 from the original precinct camera](114-eclipse.webp)](114-eclipse.webp)

Among seeds 0 through 511, 136 sites have two pools, 255 have a pool and a kiln, and 121 have two kilns. Try seed 2 for a mixed pair. The buildings have a common plan across all three arrangements.

## Try it

From the workspace root, with a display available, start at the bridge with

```sh
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 73 --walk-eclipse
```

Move with **WASD** and look with the **arrow keys**. **F** jumps to the upper walk, **R** returns to the bridge and **Escape** exits. To climb on foot, turn right or left just inside the arch and follow the curve of the wall.

To reproduce the matched views and the kiln, run

```sh
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56
export MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_QUARTER_AUDIT=1
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 73 eclipse relic portal apse
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 114 eclipse-west-kiln
```

## Checks and cost

The geometry survey checks support and clearance along the approach, both stairs, the gallery ring, room crossings and garden paths across **512 seeds**. It also checks the spires against the mosaic. A separate preview test starts on the bridge, climbs one flight, crosses to the other and walks back down. The preview uses a geometric step test. Production player collision and navigation still need a playtest.

```sh
cargo test --locked -p urbanization-developments --lib eclipse_corpus -- --ignored --nocapture
cargo test --locked -p maybraid-world-playground --example quarters eclipse
```

Seed 73 grew from 3,259 to 4,262 pieces. The generator emits **4,262–4,388 instances** across the survey. At 48 bytes each the raw instance data takes 200–206 KiB, before bounds, templates and render buffers. The whole precinct stays resident as one page. The capture counts 59 renderer entities in seed 73 and 57 in seed 114, including three lights in each. These counts exclude the surrounding landscape and vegetation. There is no per-room streaming here.

The 2,688 tiles share 336 visibility boxes. Each group of eight stays eligible at distance so the brass pattern survives the approach. The GPU still rejects groups outside the view. The star field uses the 96 m façade range, hall furniture 24 m and small table pieces 16 m. The same indirect renderer handles the shadows. The cost of keeping the mosaic at distance is visible in the counts. From the archive, the shadow views still include much of the exterior.

[GPU readbacks](Buffers.csv) from the software Vulkan capture run measure submitted geometry and buffer sizes. They do not predict frame time on a player’s GPU.

| Seed | View | Resident page bytes | Camera instances | Camera triangles | Shadow triangles |
|---:|---|---:|---:|---:|---:|
| 73 | eclipse | 703,192 | 3,519 | 80,940 | 81,312 |
| 73 | eclipse-nave | 703,192 | 2,187 | 57,668 | 96,804 |
| 73 | eclipse-crescent | 703,192 | 1,693 | 46,028 | 96,892 |
| 73 | eclipse-library | 703,192 | 171 | 7,064 | 99,324 |
| 114 | eclipse-west-kiln | 730,000 | 3,135 | 80,800 | 97,720 |
