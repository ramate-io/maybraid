# Meridian · The long arch

**[Current review · Enter the marble wings, visit the outdoor amphitheatre and compare the hangar](Works.md)**

The images and counts below document an earlier version.

[![The approach from the bridge](long-rise.webp)](long-rise.webp)

A single ellipse springs from the deck again. Narrow joints cross the white marble face, copper points descend along both shoulders and nineteen dark ribs recede over the flight lane. The last rib stands 40 metres farther back than it did in the [white vault](Marble.md).

| Dimension | White vault | Long arch |
| --- | ---: | ---: |
| Crown above deck | 114 m | 108 m |
| Clear width between inner ribs at deck level | 43 m | 92 m |
| Covered length | 55 m | 95 m |
| Quay length | 78 m | 118 m |
| Furnished floors | 16 | 28 |
| Interior trees | 3 | 17 |

## The three profiles

The [original arch](old-span.webp) gave the gate its continuous curve and dark lining. The [ochre variant](README.md) keeps its 58 m crown. The two larger forms use the same ship dimensions and camera positions relative to the bridge. The long arch occupies a different patch of the same valley because the enlarged site reached water.

| Ochre | White vault | Long arch |
| --- | --- | --- |
| [![Ochre gate](ochre-rise.webp)](ochre-rise.webp) | [![White gate](marble-rise.webp)](marble-rise.webp) | [![Long gate](long-rise.webp)](long-rise.webp) |
| [![Short span](span.webp)](span.webp) | [![White span](marble-span.webp)](marble-span.webp) | [![Long span](long-span.webp)](long-span.webp) |
| [![Ochre from above](ochre-valley.webp)](ochre-valley.webp) | [![White from above](marble-valley.webp)](marble-valley.webp) | [![Long from above](long-valley.webp)](long-valley.webp) |

[![Full length of the hangar and the covered quays](long-length.webp)](long-length.webp)

## Inside the wings

The previous white vault had solid upper bands behind its rows of slits. Its occupied space was in the six workshops and two customs houses below. Those buildings remain. The new wing interiors occupy the lower ten metres of the arch itself.

Three crossings pierce each wing. Each opens into a two-storey hall with a public aisle, counters on either side and a door to each gallery. From the pool, walk through a ground-floor hall to the quay. Take a workshop stair to the upper level, then come back through a different hall to the inner observation walk. The arch above the rooms remains solid.

| Through a ground-floor hall | Upper hall on the opposite bank |
| --- | --- |
| [![Tables beside the crossing](long-wing.webp)](long-wing.webp) | [![Upstairs](long-upper.webp)](long-upper.webp) |

## The park

[![Garden with two terraces](long-garden.webp)](long-garden.webp)

Nine trees shade two curved walks and a reflecting pool between the front and middle crossings. Across the flight lane, eight trees flank a straighter promenade in the rear bay. The two plantings follow the seeded crossing positions. Eight more trees line the water channels outside the entrance.

| Above the terraces | From the seat |
| --- | --- |
| [![Garden from above](long-terrace.webp)](long-terrace.webp) | [![Poolside seat](long-bench.webp)](long-bench.webp) |
| [![On the garden path](long-grove.webp)](long-grove.webp) | [![Beneath the courier](long-axis.webp)](long-axis.webp) |
| [![Grove](long-orchard.webp)](long-orchard.webp) | [![Observation walk](long-watch.webp)](long-watch.webp) |

## Routes and cost

The survey tested both levels of every crossing, the two garden walks, the grove, the full launch lane and the [existing port routes](README.md#routes-and-cost) with all the furniture present. All 512 seeds passed, with 504 different stair and ship arrangements and 14,336 furnished floors. These probes check floor support and selected solid geometry. Player-controller traversal and hardware frame times still need testing.

The plan stores a 32-bit seed and a layout flag in eight bytes. Floor addresses remain one byte. Up to six furnished floors load at a time, entering within 18 m and leaving beyond 22 m. The long arch has 6,794 base instances on seed 73. Across 512 seeds the highest bound for the base plus its six largest pages was 7,340 instances.

The renderer counted these triangles for opaque district geometry on seed 73. The first three rows use matching camera positions relative to the bridge. The garden viewpoints differ. The counts exclude trees, terrain and transparent canopies. A part can draw into several shadow cascades. See the [long arch](LongBuffers.csv) and [white vault](MarbleBuffers.csv) captures for individual views.

| View | White vault camera | Long arch camera | White vault shadow | Long arch shadow |
| --- | ---: | ---: | ---: | ---: |
| Bridge | 155,744 | 163,892 | 208,088 | 241,524 |
| Approach | 122,684 | 181,564 | 123,008 | 183,712 |
| Valley | 82,896 | 160,536 | 82,968 | 160,608 |
| Hall | — | 159,176 | — | 282,952 |
| Garden | 39,044 | 112,460 | 219,480 | 286,820 |

### Reproduce

The long arch is the default. Use `--marble-vault` or `--ochre-vault` to load either shorter variant at its original site.

```sh
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy
export MAYBRAID_SKY_PHASE=0.56 MAYBRAID_QUARTER_AUDIT=1
cargo run --locked -p maybraid-world-playground --example quarters -- out/long 73 \
  meridian-rise meridian-length meridian-valley meridian-garden meridian-wing \
  meridian-terrace meridian-bench meridian-upper meridian-orchard meridian-watch \
  meridian-grove meridian-axis meridian-portal meridian-approach span port flight
cargo test --locked -p urbanization-developments --lib meridian_corpus -- --ignored --nocapture
```
