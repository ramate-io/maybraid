# Ring Hall · Two market halls

Both designs are available on the same site. The seed chooses a style unless you pin one. Seed **1** gives Arcade, while **73**, **114** and **0** retain the Suspended markets shown below.

| Arcade · Seed 1 | Suspended · Seed 73 |
| --- | --- |
| [![Arcade roof](1-ring.webp)](1-ring.webp) | [![Suspended roof](73-ring.webp)](73-ring.webp) |
| [![Open court](1-trading.webp)](1-trading.webp) | [![Court below the display](73-trading.webp)](73-trading.webp) |
| [![Arcade landing](1-landing.webp)](1-landing.webp) | [![Suspended landing](73-landing.webp)](73-landing.webp) |

**Arcade** keeps the low striped canopy, bright central well, straight stairs and 48 freestanding counters. The three trading levels each have a continuous gallery. The entry posts now straddle the four approaches and the braces sit below the upper floors. Counter displays remain visible from across the court while the stocked shelves load nearby.

| At the counter | Straight stair | Upper gallery |
| --- | --- | --- |
| [![Market counter](1-ring-stalls.webp)](1-ring-stalls.webp) | [![Stair](1-ring-stair.webp)](1-ring-stair.webp) | [![Upper walk](1-ring-upper.webp)](1-ring-upper.webp) |

**Suspended** keeps the high sails, curved stairs, bridges, through shops and rooftop seating. Its three gallery layouts are independent of the style choice.

## Choose a style

Use the same seed to compare the variants. Omit the style flag for automatic selection.

```sh
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 73 --walk-ring --ring-style=arcade
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 73 --walk-ring --ring-style=suspended
```

**R** returns to the entrance, **N** to the court and **T** to the stairs. **L** visits the stalls or suspended display. **F** takes you to the highest walkable level. For photographs, replace `--walk-ring` with `ring trading landing`. Use separate output folders to keep both sets.

In Rust, `Quarter::generate(QuarterKind::Halles, seed)` selects automatically. Use `Quarter::ring(RingPlan::with_style(seed, RingStyle::Arcade))` or `RingStyle::Suspended` to pin the design. The optional plan still fits in eight bytes, including the seed and style. Both variants use one-byte shop addresses and retain at most six nearby detail pages plus the shell.

The first 512 seeds selected Arcade 265 times and Suspended 247 times. The preview survey tested both styles at every seed. It reached all 24,576 Arcade counters and crossed all 24,576 Suspended shops. [Renderer samples](Variants.csv) cover both styles in one capture run. At the market-floor camera, Arcade on seed 1 selected 226,200 camera triangles and 494,096 shadow triangles. Suspended on seed 73 selected 112,090 and 216,226 respectively. These are geometry counts on software Vulkan. Production player traversal and hardware timing remain unverified.

## Suspended market study

At the top of either stair, step through the shop straight ahead. Out back, follow the freight walk toward the entrance. A second shop leads back to the next flight. This route works even when the gallery has a missing section.

[![The upper crossing between the hanging cloths](73-ring-span.webp)](73-ring-span.webp)

[Before and after](#before-and-after) · [Three markets](#three-markets) · [Inside](#inside) · [Walk it](#walk-it) · [Generation and cost](#generation-and-cost)

## Before and after

These are the original reference images and the Suspended revision. The restored Arcade above includes small changes to the entry paths and shelf loading.

Same seed 73, site, sun, lenses and camera poses as the [earlier generator](https://github.com/ramate-io/maybraid/tree/6616c0bd8fec94844c0f54110ed5f1fbcdf88fa0). Select any image or plan to enlarge it.

| Earlier | Ring Hall today |
| --- | --- |
| [![Earlier · Roofline](old-ring.webp)](old-ring.webp) | [![Revised · Roofline](73-ring.webp)](73-ring.webp) |
| [![Earlier · Market floor](old-trading.webp)](old-trading.webp) | [![Revised · Market floor](73-trading.webp)](73-trading.webp) |
| [![Earlier · Stair landing](old-landing.webp)](old-landing.webp) | [![Revised · Stair landing](73-landing.webp)](73-landing.webp) |

The old hall had a brighter, uninterrupted view up to the canopy. The new one trades some of that daylight for an inhabited crossing. A lantern beneath it marks the center from the floor. The storefronts carry a public sample of each trade even when the furniture inside has unloaded.

| The entry awning | At the edge of the well |
| --- | --- |
| [![The entry awning](73-ring-approach.webp)](73-ring-approach.webp) | [![At the edge of the well](73-ring-sky.webp)](73-ring-sky.webp) |

## Three markets

The entrance is at the bottom of each plan. Gold steps flank the central well. Mint marks shop doors and crossings. Dark gaps are open to the level below. Pale dots mark raised thresholds. The plans simplify the furnishings and railings.

**W** wholesale · **C** ceramics · **S** storage · **L** loom · **T** tea · **A** auction

### 73 · Full ring

Both galleries are continuous. Leave the upper auction rooms for a direct crossing, or follow the gallery past the four smaller wells.

| Ground | Middle | Upper | Roof |
| --- | --- | --- | --- |
| [![Seed 73 · level 0](73-0.svg)](73-0.svg) | [![Seed 73 · level 1](73-1.svg)](73-1.svg) | [![Seed 73 · level 2](73-2.svg)](73-2.svg) | [![Seed 73 · level 3](73-3.svg)](73-3.svg) |

| The tensioned roof | Below the display | Side well |
| --- | --- | --- |
| [![The tensioned roof](73-ring-skyline.webp)](73-ring-skyline.webp) | [![Below the display](73-ring-court.webp)](73-ring-court.webp) | [![Side well](73-ring-well.webp)](73-ring-well.webp) |

### 114 · Alternating gaps

The middle gallery breaks on the left. The upper one breaks on the right. A visitor who turns toward the open edge can see the freight walk beyond the well and get there through the neighboring shops.

| Middle | Upper | From the gallery |
| --- | --- | --- |
| [![Seed 114 · level 1](114-1.svg)](114-1.svg) | [![Seed 114 · level 2](114-2.svg)](114-2.svg) | [![The broken gallery](114-ring-well.webp)](114-ring-well.webp) |

| Masts | Canopy | From below | On the crossing |
| --- | --- | --- | --- |
| [![Masts](114-ring-skyline.webp)](114-ring-skyline.webp) | [![Canopy](114-ring.webp)](114-ring.webp) | [![From below](114-ring-court.webp)](114-ring-court.webp) | [![On the crossing](114-ring-span.webp)](114-ring-span.webp) |

### 0 · Split galleries

Both side bays open on both upper levels. A narrow crossing below the display deck connects the two halves. Try taking a bridge on the outward trip and using the shops on the return.

| Middle | Upper | From the gallery |
| --- | --- | --- |
| [![Seed 0 · level 1](0-1.svg)](0-1.svg) | [![Seed 0 · level 2](0-2.svg)](0-2.svg) | [![The larger opening](0-ring-well.webp)](0-ring-well.webp) |

| Masts | Canopy | Two crossings | The display |
| --- | --- | --- | --- |
| [![Masts](0-ring-skyline.webp)](0-ring-skyline.webp) | [![Canopy](0-ring.webp)](0-ring.webp) | [![Two crossings](0-ring-court.webp)](0-ring-court.webp) | [![The display](0-ring-span.webp)](0-ring-span.webp) |

## Inside

Seed 73 has sixteen rooms per trading floor. The four other bays carry streets at ground level and light wells above. A shop may have a three-step rise of 54 cm at each door. The aisles stay clear even in the divided stores.

| Behind the stockroom partition | Loom and bolts | A raised auction room |
| --- | --- | --- |
| [![Behind the stockroom partition](73-ring-store.webp)](73-ring-store.webp) | [![Loom and bolts](73-ring-loom.webp)](73-ring-loom.webp) | [![A raised auction room](73-ring-auction.webp)](73-ring-auction.webp) |

| First flight | Above the shops | One of four roof tables |
| --- | --- | --- |
| [![First flight](73-ring-stair.webp)](73-ring-stair.webp) | [![Above the shops](73-ring-roof.webp)](73-ring-roof.webp) | [![One of four roof tables](73-ring-feast.webp)](73-ring-feast.webp) |

## Walk it

Run from the workspace root with a display available. Try seed 0 for both bridges.

```sh
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 0 --walk-ring --ring-style=suspended
```

Move with **WASD**, look with the **arrow keys** and exit with **Escape**. **R** returns to the entrance, **N** to the court, **T** to the first stair, **L** to the suspended display and **F** to the roof.

To capture the same views on multiple sites, use

```sh
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56
export MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_QUARTER_AUDIT=1
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 73 --ring-style=suspended --ring-seeds=73,114,0 ring trading landing ring-span ring-court ring-skyline ring-well
```

## Generation and cost

With Suspended pinned across [512 seeds](Sites.csv), 173 have full rings, 165 alternate gaps and 174 split both galleries. There were 128 combinations of openings, display level and bridge angles. All 512 sequences of room use and raised floors differed. The footprint, four entrances, stair positions and outer walk stay fixed. Within each quadrant the arrangement rotates a four-room sequence, so room shapes still repeat.

The site table uses layout codes 0, 1 and 2 in the order above. Gap flags describe the middle floor. The upper floor swaps them. A zero bridge angle means no crossing. Read the room string from the ground up in groups of sixteen, starting just right of the entrance and continuing toward the right-hand well. Uppercase means raised.

The [generator](../../../maybraid/world/layers/urbanization/developments/src/quarters/ring.rs) uses a four-byte seed, a style selection and a one-byte local room address. These sizes exclude the generated geometry, entity bookkeeping and preview collision index. The shell includes the circulating routes and public displays. It ranges from 4,012 to 4,131 instances. Building all merchandise at once would add another 2,086 to 2,302 instances.

* The preview selects up to six nearby shops on the CPU. It scales vertical distance by 2.15, admits rooms within 12.6 m of their center in that metric and gives resident rooms a 2 m preference.
* The shared GPU path selects geometry within resident pages. The nominal group distances are 24 m for interior furnishings and 16 m for pottery details. The collision survey loads all furnishings independently.
* Seed 73 originally placed 4,905 pieces. Its new shell has 4,042, including 264 pieces for public displays. Its six heaviest shops would add 384 pieces for a total of 4,426. Across the survey the largest shell plus its six heaviest shops was 4,545 at seed 92. This is a conservative bound because those shops may be far apart. Counts alone cannot establish a frame-time improvement.

| View · seed 73 | Resident instances | Pages¹ | Camera triangles | Shadow triangles | Upload bytes² |
| --- | --- | --- | --- | --- | --- |
| ring | 4,042 | 1 | 135,428 | 135,612 | 1,153,776 |
| trading | 4,304 | 6 | 112,090 | 216,226 | 32,944 |
| ring-span | 4,135 | 4 | 109,102 | 217,102 | 54,384 |
| ring-feast | 4,112 | 3 | 51,004 | 205,554 | 6,304 |
| ring-loom | 4,306 | 7 | 45,680 | 217,318 | 13,968 |

¹ Includes the shell. ² Uploads depend on the preceding view and cached templates. [All renderer samples](Buffers.csv) come from two capture runs under software Vulkan. The shadow column is the shadow selection count. It does not measure the cost of the cascades on target hardware.

### Checks

The [survey](../../../maybraid/world/layers/urbanization/developments/src/quarters/ring/checks.rs) exercised all 24,576 furnished shop routes at strides up to 6.4 cm, plus the galleries, freight loops, entrances, bridges, stairs and roof approaches. A separate [walk test](../../../maybraid/world/playground/examples/quarters/walk.rs) takes both stair routes to the roof and back on seeds 73, 114 and 0 without teleporting. An extended run of that walk on seeds 0–511 completed all 1,024 round trips. This is a quarters preview. Integration with production collision and the full player controller remains open.

```sh
cargo test --locked -p maybraid-world-playground -p urbanization-developments -p building-shaders --lib --example quarters
MAYBRAID_RING_STRIDES=1 cargo test --locked -p urbanization-developments --lib ring_corpus -- --ignored --nocapture
```
