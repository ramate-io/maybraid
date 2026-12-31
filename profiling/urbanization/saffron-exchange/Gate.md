# Saffron Exchange · The gates

[Compare the current round gate with this arched gallery](Roofs.md). The images below show the gallery variant.

The old limestone walk and broad market flags are back. On the causeway, a pair of shaded galleries now frames the entrance. Look for the suspended weights set into the stonework here and again under the market arch.

Seed 73, fixed cameras and lighting. The first two images on the left use the previous build with added camera positions. The remaining left-hand views are from the [previous review](README.md).

| Previous pass | Revised |
| --- | --- |
| [![Causeway before](gate/causeway-before.webp)](gate/causeway-before.webp) | [![Causeway now](gate/causeway.webp)](gate/causeway.webp) |
| [![Threshold before](gate/customs-before.webp)](gate/customs-before.webp) | [![Threshold now](gate/customs.webp)](gate/customs.webp) |
| [![Market arch before](views/saffron-gate.webp)](views/saffron-gate.webp) | [![Market arch now](gate/saffron-gate.webp)](gate/saffron-gate.webp) |
| [![Street before](views/lane.webp)](views/lane.webp) | [![Street now](gate/lane.webp)](gate/lane.webp) |
| [![Vault before](views/bazaar.webp)](views/bazaar.webp) | [![Vault now](gate/bazaar.webp)](gate/bazaar.webp) |
| [![Wall walk before](views/rampart.webp)](views/rampart.webp) | [![Wall walk now](gate/rampart.webp)](gate/rampart.webp) |
| [![Skyline before](views/town.webp)](views/town.webp) | [![Skyline now](gate/town.webp)](gate/town.webp) |

## Two ways through the market

The default follows the older bazaar paving. Chipped edges and uneven joints pick up the light across each slab. The rust border and jade diamonds sit flush with the surface. The wall walk has its own smaller limestone blocks and sandstone parapets.

The brass inlay remains available with the same seed. Both options use the same merchant register, street layout and stock.

| Worn flags · default | Brass inlay · optional |
| --- | --- |
| [![Flags beneath the vault](gate/bazaar.webp)](gate/bazaar.webp) | [![Inlaid road beneath the vault](gate/bazaar-inlaid.webp)](gate/bazaar-inlaid.webp) |
| [![Flagstone street](gate/lane.webp)](gate/lane.webp) | [![Inlaid street](gate/lane-inlaid.webp)](gate/lane-inlaid.webp) |

## The gatehouses

Stone buttresses support the watch galleries. Narrow bronze fins shade the openings under each upswept roof. A counterweight hangs in a recessed channel on each face. The narrower piers at the vault repeat that detail alongside the lamps. The gatehouses remain exterior structures.

## The north passage

The northern causeway used to end at a solid tower base. An arch now carries the same lantern and dome above the route to the fountain. The path from the south still meets the trading floor first.

| From the north causeway | From the fountain |
| --- | --- |
| [![North passage](gate/north-passage.webp)](gate/north-passage.webp) | [![North tower from the fountain](gate/saffron-court.webp)](gate/saffron-court.webp) |

## Verification

The paving test compares both seeded quarters after normalizing the finish of a single slab. The jade lozenges share that surface with the flags. They add no placements to the street.

Clearance probes follow the center and two lines 1.7 m to either side through both principal gates. They use a 70 cm wide, 1.8 m tall walker. These are geometry checks in the quarters example. Full player-controller traversal and hardware GPU timing remain unverified.

On seed 73 the changes add 126 exterior instances, taking the shell from 4,428 to **4,554**. The shell, lights and eight largest floor payloads total **248,544 bytes**. The 960-byte register still describes 37 merchant houses with 87 furnished floors.

Seeds 0–511 yielded 70–99 furnished floors. The highest shell plus eight-floor count was 5,344 instances. Each case stayed within the 256 KiB logical budget including lamps. GPU buffers and cached mesh templates are separate.

| View | Resident floors | Camera triangles | GPU page bytes | Mesh template bytes | Shadow submissions |
| --- | ---: | ---: | ---: | ---: | ---: |
| Causeway | 0 | 358,032 | 939,464 | 1,585,888 | 1,259 |
| Threshold | 4 | 392,094 | 988,700 | 1,612,160 | 1,803 |
| North passage | 4 | 381,438 | 991,456 | 1,618,880 | 2,031 |
| Market arch | 8 | 417,112 | 1,061,632 | 1,625,600 | 2,538 |
| Street | 8 | 463,866 | 1,049,524 | 1,625,600 | 2,289 |
| Vault | 8 | 337,284 | 1,051,136 | 1,625,600 | 2,377 |
| Wall walk | 8 | 87,036 | 1,044,220 | 1,625,600 | 2,121 |
| Skyline | 0 | 407,388 | 939,464 | 1,625,600 | 855 |

The causeway starts cold. Subsequent views reuse templates. Shadow submissions include empty indirect draws across cascades.

## Reproduce

These captures use seed 73, native materials, software Vulkan, low shadows and sky phase 0.56. Select the second surface on this gate with `Quarter::exchange_with_gate(seed, ExchangePaving::Inlaid, ExchangeGate::Gallery)` or add `--inlaid` to the quarters example.

```sh
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56
export MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_QUARTER_AUDIT=1
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/gates 73 --gallery-gate causeway customs north-passage saffron-gate lane bazaar rampart town saffron-court
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/inlaid 73 --gallery-gate --inlaid bazaar lane
```
