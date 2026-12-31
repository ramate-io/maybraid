# Confluence · Weathering on the quay

[The two finishes](#canal-houses) · [Street comparisons](#from-the-street) · [The apothecary](#the-apothecary) · [Plans and circulation](../README.md#the-hillside)

## Canal houses

Each canal house gets a matched pair of posts. About two in three get the older green alloy, with shallow seams in the shaft and small pits in the patina. The others keep the brushed finish. Both retain the three bronze rings near the foot.

| Banded alloy | Brushed alloy |
|---|---|
| [![Banded post](canal-bands.webp)](canal-bands.webp) | [![Brushed post](canal-brush.webp)](canal-brush.webp) |

These are two different shops on the same hill. The finish follows the lot seed independently of the trade, height and stair layout. Across [512 fixed-slope plans](Finishes.csv), 3,343 canal houses had banded posts and 1,721 had brushed posts. Both finishes appeared on 501 sites. The [street and house plans](../Sites.csv) matched the preceding pass on every seed.

## From the street

Read each row from left to right. The first image shows the original street study. The middle image shows the first version with full interiors. The last shows the occupied market with weathered frontages. All three use seed 73 on the same terrain.

| Original | First occupied version | Weathered |
|---|---|---|
| [![Original lantern street](../prior-fork.webp)](../prior-fork.webp) | [![Brushed shafts](../fork.webp)](../fork.webp) | [![Current lantern street](fork.webp)](fork.webp) |
| [![Original bend](../prior-crook.webp)](../prior-crook.webp) | [![Occupied bend](../crook.webp)](../crook.webp) | [![Earthen pier opposite the canal house](crook.webp)](crook.webp) |
| [![Original workshops](../prior-row.webp)](../prior-row.webp) | [![Occupied workshops](../stairs.webp)](../stairs.webp) | [![Worn workshop fronts](stairs.webp)](stairs.webp) |
| [![Original incline](../prior-incline.webp)](../prior-incline.webp) | [![Occupied incline](../incline.webp)](../incline.webp) | [![Worn lime uphill](incline.webp)](incline.webp) |
| [![Original corner](../prior-bend.webp)](../prior-bend.webp) | [![Occupied corner](../row.webp)](../row.webp) | [![Corner today](row.webp)](row.webp) |

## The apothecary

The plaster wears through to a darker, warmer undercoat that continues around the side walls. Look next to the rain chain, above the lintel and around the timber ends. Inside, the same aisle leads past the drawers to the court. The stair, furnishings and room plans are unchanged.

| Last pass | Weathered |
|---|---|
| [![Rain house before](../rain-house.webp)](../rain-house.webp) | [![Rain house after](rain-house.webp)](rain-house.webp) |
| [![Jar before](../rain-chain.webp)](../rain-chain.webp) | [![Jar after](rain-chain.webp)](rain-chain.webp) |
| [![Door before](../clay-door.webp)](../clay-door.webp) | [![Door after](clay-door.webp)](clay-door.webp) |
| [![Counter before](../hollow-shop.webp)](../hollow-shop.webp) | [![Counter after](hollow-shop.webp)](hollow-shop.webp) |
| [![Loft before](../hollow-home.webp)](../hollow-home.webp) | [![Loft after](hollow-home.webp)](hollow-home.webp) |

## Rendering

The quarter renderer normally gives district metal a brushed reflection. The banded shafts select the original iron recipe instead. Parallax occlusion mapping (POM) resolves its joints up close, then fades with distance and pixel coverage. The brass collars remain geometry. The worn lime uses the existing plaster height and color functions with finer patches and more exposed undercoat. Both finishes recover the original warm bounce in shade. Street flags now keep their chipped edges and joint spacing all the way down the hill. Low stretches had been switching to a courtyard inlay when they fell below the site origin.

The shell still uses 9,147 instances. The new finish IDs share the existing geometry and use the high byte of the existing color field. Across ten shared camera positions, resident instance counts stayed the same. The new finishes added 1–15 camera batches and 15–18 shadow batches. The banded posts cost more to shade up close. [New capture counters](Buffers.csv) and [previous counters](../Buffers.csv) show the draw workload. GPU frame time remains unmeasured.

```sh
cargo run -p maybraid-world-playground --example quarters -- OUT 73 confluence canal-bands canal-brush fork crook stairs incline row rain-house rain-chain clay-door hollow-shop hollow-home
cargo run -p maybraid-world-playground --example quarters -- OUT 73 --walk-confluence
```

Each close-up camera appears when the seed includes its finish. Use `legacy` for the original street study.
