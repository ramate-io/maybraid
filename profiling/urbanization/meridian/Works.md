# Meridian · Inside the marble wings

[![The high slotted wing on the white marble vault](works-fins.webp)](works-fins.webp)

The row of fins in the [original white vault](Marble.md) backed onto solid stone. There is now a gallery behind it, **41.5 m above the launch deck**. Both wings have their own stairs. Each connects the front windows to the rear windows along a 55 m promenade.

[Try the walk](#try-the-walk) · [Visit the waiting garden](#the-waiting-garden) · [Compare the hangar](#the-working-floor) · [Check routes and cost](#routes-and-cost)

## Behind the fins

Take a workshop stair to the upper quay. At the crossing nearest the bridge, follow the copper strip to the lit stair entrance. Eight flights turn back and forth inside the pier. At the top, turn out towards the berths.

| The first crossing | Inside the stair |
| --- | --- |
| [![The lit turn off the quay crossing](works-landing.webp)](works-landing.webp) | [![The first of eight flights](works-stair.webp)](works-stair.webp) |

[![The mess tables and hanging lamps behind the front fins](works-screen.webp)](works-screen.webp)

The front room has a pair of mess tables. The blue path leads past a shipwright’s suspended hull to the chart tables at the far end. The outer colonnade gives a second route back.

| Along the promenade | The suspended hull |
| --- | --- |
| [![Towards the rear screen](works-promenade.webp)](works-promenade.webp) | [![The suspended shell](works-exhibit.webp)](works-exhibit.webp) |
| **At the front sill** | **At the rear desks** |
| [![Looking between two fins](works-sill.webp)](works-sill.webp) | [![Chart tables in the rear room](works-charts.webp)](works-charts.webp) |

### Try the walk

Run the native inspection mode from the repository root. It selects the marble variant and starts on the quay crossing. For a quick look behind the fins press **F**.

```sh
MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56 \
  cargo run --locked -p maybraid-world-playground --example quarters -- out/wing 73 --walk-wing
```

| Keys | Action |
| --- | --- |
| W A S D | Walk and strafe |
| Arrow keys | Look around |
| Tab | Start in the opposite wing |
| F / R | Visit the upper hall / return to the crossing |
| Escape | Exit |

This mode follows generated block surfaces on the first crossing, in the stairwells and in the upper galleries. It has simplified collision for the walls, desks and guards. The production player controller still needs a traversal test.

## The waiting garden

[![The open-air bowl and the hangar beyond](works-wait.webp)](works-wait.webp)

Turn right from the approach bridge before customs. The **33 m bowl** sits beside the bridge in open air. Twelve trees shade the rim. Six wood-edged tiers descend 3.24 m to a small pool. Walk round the rim, take either of the two 18-step aisles down and leave by the gate onto the quay.

| The two entrances | Seats facing the pool |
| --- | --- |
| [![Looking down on the waiting garden](works-bowl.webp)](works-bowl.webp) | [![From the upper rim](works-garden.webp)](works-garden.webp) |
| **From the benches** | **From the lower court** |
| [![Wooden seat edges](works-bench.webp)](works-bench.webp) | [![View from beside the pool](works-grove.webp)](works-grove.webp) |

## The working floor

All three vaults now have a clear launch lane and no trees under the roof. Gantry tracks fit between the cross streets selected by the seed. One bank handles engines, the other takes strapped cargo. The longer floor has space for a second gantry and two extra engines. The equipment is static.

| Earlier long arch | Current long arch |
| --- | --- |
| [![The former garden under the arch](long-watch.webp)](long-watch.webp) | [![Looking across to the gantries](works-watch.webp)](works-watch.webp) |
| [![The former approach](long-span.webp)](long-span.webp) | [![The cleared approach](works-span.webp)](works-span.webp) |
| [![The former apron](long-length.webp)](long-length.webp) | [![The park outside the hangar](works-length.webp)](works-length.webp) |

[![Cross streets and the marked launch lane](works-yard.webp)](works-yard.webp)

[![Engine hoist and operator station](works-crane.webp)](works-crane.webp)

| Service cradle | Freight siding |
| --- | --- |
| [![Engine under the hoist](works-engine.webp)](works-engine.webp) | [![Cargo between crossings](works-cargo.webp)](works-cargo.webp) |

## Routes and cost

The route survey checks 512 seeds per vault with furnishings present. It samples support and clearance at the stairs, crossings, berth approaches, park entrances, rim and lower court. A separate preview test walks up and back through both wings on seeds 0, 73 and 114.

The plan holds a seed and vault choice in eight bytes. Room keys take one byte. At most six furnishing pages are resident, entering within 18 m and leaving beyond 22 m. The table bounds the base plus the six largest room payloads across the survey. It counts logical instances only. Trees, lights, GPU buffers and allocator overhead are separate.

| Vault | Furnished spaces | Base on seed 73 | Largest bound | Bytes at bound |
| --- | ---: | ---: | ---: | ---: |
| Ochre | 16 | 6,056 | 6,596 | 316,608 |
| Marble | 20 | 6,833 | 7,373 | 353,904 |
| Long | 28 | 7,026 | 7,572 | 363,456 |

[Renderer counts for seed 73](WorksBuffers.csv) include camera and shadow triangle counts for opaque district geometry. They exclude terrain, groves and transparent canopies. The counts describe these views on the software renderer. Hardware frame times remain unmeasured.

The largest increase in these matching views is on the marble approach. The camera draws 46% more triangles there. On the long arch the camera draws 20% more on approach and 8% fewer from the gallery. At the mess tables the camera draws only 7,428 triangles while shadows still draw 225,644. The shadow pass is worth profiling on a target GPU.

| View | Earlier camera | Current camera | Earlier shadows | Current shadows |
| --- | ---: | ---: | ---: | ---: |
| [Marble approach](MarbleBuffers.csv) | 122,684 | 179,508 | 123,008 | 180,060 |
| [Long approach](LongBuffers.csv) | 181,564 | 218,180 | 183,712 | 222,904 |
| Long bridge | 163,892 | 171,420 | 241,524 | 262,060 |
| Long gallery | 127,216 | 116,680 | 269,128 | 273,664 |

### Reproduce

```sh
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy
export MAYBRAID_SKY_PHASE=0.56 MAYBRAID_QUARTER_AUDIT=1
cargo run --locked -p maybraid-world-playground --example quarters -- out/works 73 \
  meridian-wait meridian-garden meridian-bowl meridian-terrace meridian-crane \
  meridian-cargo meridian-engine meridian-yard meridian-length meridian-watch \
  span meridian-rise meridian-bench meridian-grove
cargo run --locked -p maybraid-world-playground --example quarters -- out/wings 73 \
  --marble-vault meridian-fins meridian-screen meridian-stair meridian-exhibit \
  meridian-promenade meridian-charts meridian-sill meridian-landing meridian-rise meridian-watch
cargo test --locked -p maybraid-world-playground --example quarters walk_both_wings
cargo test --locked -p urbanization-developments --lib meridian_ -- --ignored --nocapture
```
