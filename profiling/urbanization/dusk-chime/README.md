# Dusk Chime · Above the lanterns

[Compare the new street plans, merchant houses and bell courts](streets/README.md). This page records the first inhabited pass. Seed 73 still uses this layout.

[Street comparison](#the-same-three-climbs) · [Crossings](#behind-the-shops) · [Bell court](#the-bell-walk) · [Plan](#where-the-back-doors-lead) · [Walk it](#walk-it)

At the third landing, go into the coffee shop. Take the stair past the cloth samples. The doorway beyond the bed leads across a covered gallery into the baker’s home. Go down through the bakery and you’re on the next street.

[![Looking from the coffee roaster’s loft across to the bakery](gallery.webp)](gallery.webp)

## The same three climbs

Seed 73 on the Discovery hillside. The public route keeps its three lantern strings per landing, worn stone steps and timber shopfronts. Look inside the door on the left in the second pair. You can see the stair from the street.

| Earlier market | Inhabited market |
|---|---|
| [![Earlier first landing](old-climb.webp)](old-climb.webp) | [![First landing](climb.webp)](climb.webp) |
| [![Earlier lanterns](old-wire.webp)](old-wire.webp) | [![Shop stairs below the lanterns](wire.webp)](wire.webp) |
| [![Earlier roofscape](old-eaves.webp)](old-eaves.webp) | [![Lofts and open stalls](eaves.webp)](eaves.webp) |
| [![Earlier bell arch](old-chime.webp)](old-chime.webp) | [![Timber walk over the arch](chime.webp)](chime.webp) |

### At arm’s length

In seed 73, twenty doorways have a 34 mm alloy lining set inside the timber. On 24 counters, nine pale glazed pins sit in a thin strip of metal. The dots are fixed inlays that pick up light from the room. They require no particle system or extra light.

[![Inlaid edge of the potter’s worktop](inlay.webp)](inlay.webp)

## Behind the shops

All 42 addresses have a trade. Five of them are open stalls in this seed. The other shops have either a single floor or a stair up to a furnished home. The timber screens, linen shades and roof heights vary along the street.

| No. 14 · Coffee roaster | No. 15 · Baker |
|---|---|
| [![Coffee shop](hollow-shop.webp)](hollow-shop.webp) | [![Baker’s loft](neighbor.webp)](neighbor.webp) |
| [![Loft and gallery entrance](hollow-home.webp)](hollow-home.webp) | [![Looking up from below the crossing](side-street.webp)](side-street.webp) |

Some neighbors share a workbench at street level. Others have a yard or a seat in the sun upstairs. Pairs without a shared door keep planting between their back walls.

| Street level | One flight up |
|---|---|
| [![Workshop joining numbers 2 and 3](shared-work.webp)](shared-work.webp) | [![Screened crossing between 14 and 15](gallery.webp)](gallery.webp) |
| [![Paved yard between 10 and 11](back-yard.webp)](back-yard.webp) | [![Garden between 16 and 17](high-garden.webp)](high-garden.webp) |

[![An open stall on the edge of the market](open-stall.webp)](open-stall.webp)

## The bell walk

Two flights of 22 steps wrap around one stone pier. At the top, a timber walk replaces the lowest skirt of roof. You can circle the bell **8.35 m above the court**, look back down the market and return through the arch. The small upper crown is ornamental.

| Ascending | On the gallery |
|---|---|
| [![Stair against the pier](bell-side.webp)](bell-side.webp) | [![Arrival at the gallery](bell-landing.webp)](bell-landing.webp) |
| [![Foot of the stair](bell-foot.webp)](bell-foot.webp) | [![The suspended bell](bell-walk.webp)](bell-walk.webp) |
| [![Turning at the half landing](bell-turn.webp)](bell-turn.webp) | [![Looking over the market](bell-market.webp)](bell-market.webp) |

## Where the back doors lead

The **seven landings and 42 addresses** stay constant. The seed varies the bends, shop proportions, stair sides, trades, lofts, open stalls, shared spaces and side of the bell stair. The generator reserves one of each kind of connection on separate landings, then varies the remaining pairs. The room layouts still share a compact stair and counter arrangement.

Gold links cross upstairs. Green links cross at street level. Terracotta houses have a loft, slate ones stay low and dotted outlines mark open stalls. The highlighted pair is 14 and 15. The bell court is schematic.

<img src="plan.svg" alt="Seed 73 with six ground and six upper crossings" width="530">

| Across [512 seeds](seeds.csv) | Seed 73 | Range |
|---|---:|---:|
| Upstairs homes | 26 | 18–33 |
| Open stalls | 5 | 0–9 |
| Shared workshops | 4 | 1–7 |
| Planted yards | 2 | 1–8 |
| Covered galleries | 2 | 1–7 |
| Raised gardens | 4 | 1–6 |
| Total connections between shops | 12 | 7–14 |

The quarter keeps the shells, stairs, crossings and bell walk in its base geometry. It reuses the hillside market’s furnishing selection, with a 9 m cutoff, a 1.35 m allowance for already loaded addresses and a limit of six addresses. At the first gallery shop in seed 73 the preview selects **785 of 4,847 furnishing parts** in addition to 14,333 base parts. These are generated part counts before rendering. GPU cost remains unmeasured.

## Walk it

From the workspace root, start at the coffee counter. Use WASD to move and the arrows to look. R returns to the shop, T goes to its stair, F to the loft, L to the gallery and N to the bell stair.

```sh
cargo run --locked -p maybraid-world-playground --example quarters -- OUT 73 --walk-chime
```

The comparison uses 1280 × 800 captures with the native style, low shadows, proxy canopy shadows and sky phase 0.56. Use separate directories for the two passes.

```sh
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_SKY_PHASE=0.56
cargo run --locked -p maybraid-world-playground --example quarters -- BEFORE 73 --legacy-chime climb wire eaves chime
cargo run --locked -p maybraid-world-playground --example quarters -- AFTER 73 climb wire eaves chime inlay hollow-shop hollow-home gallery neighbor side-street shared-work back-yard high-garden open-stall bell-side bell-foot bell-turn bell-landing bell-walk bell-market
```

The geometric survey uses a 68 cm wide probe with furnishings present. It checks the street flights, shop approaches, stairs, back doors, crossings, arch and bell walk in both directions. Across seeds 0 through 511 that covers **21,504 addresses, 12,975 lofts and 5,496 shared crossings**. A separate playground walk exercises a gallery and bell stair round trip on seeds 0, 17, 73 and 102. Both checks use preview collision geometry. Production player traversal still needs verification.

```sh
cargo test --locked -p urbanization-developments --lib chime_corpus -- --ignored --nocapture
cargo test --locked -p maybraid-world-playground --example quarters chime_walk
```

[Back to the district gallery](../final/README.md#dusk-chime)
