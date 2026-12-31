# Saffron Exchange · Watch roofs

The broad stone drums and straight lintel return. A narrow band of daylight separates each drum from its bronze roof. The opening in the center brings light onto the lookout.

## From the causeway

| Original cone | Round gate · default |
| --- | --- |
| [![Causeway · comparison](gate/causeway-before.webp)](gate/causeway-before.webp) | [![Causeway · round gate](gate/causeway-round.webp)](gate/causeway-round.webp) |
| [![Threshold · comparison](gate/customs-before.webp)](gate/customs-before.webp) | [![Threshold · round gate](gate/customs-round.webp)](gate/customs-round.webp) |

## Two gate styles

The arched galleries with upswept eaves remain available. Both designs keep the same merchants, market arch, paving choice and passage under the north tower. The lookouts are exterior details.

| Arched gallery · optional | Round gate · default |
| --- | --- |
| [![Causeway · comparison](gate/causeway.webp)](gate/causeway.webp) | [![Causeway · round gate](gate/causeway-round.webp)](gate/causeway-round.webp) |
| [![Threshold · comparison](gate/customs.webp)](gate/customs.webp) | [![Threshold · round gate](gate/customs-round.webp)](gate/customs-round.webp) |
| [![Roof detail · comparison](gate/watch-roof.webp)](gate/watch-roof.webp) | [![Roof detail · round gate](gate/watch-roof-round.webp)](gate/watch-roof-round.webp) |
| [![Skyline · comparison](gate/town.webp)](gate/town.webp) | [![Skyline · round gate](gate/town-round.webp)](gate/town-round.webp) |

## North approach

![View under the straight lintel towards the north tower and fountain](gate/north-round.webp)

## Choosing a gate

The quarters example uses the round gate by default. Add `--gallery-gate` for the arched version. Either accepts `--inlaid` for the brass-edged road. In code, use `Quarter::exchange_with_gate(seed, paving, ExchangeGate::Gallery)` to select the gallery.

```sh
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SKY_PHASE=0.56
export MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/round 73 causeway customs watch-roof town north-passage
cargo run --locked -p maybraid-world-playground --example quarters -- \
  /tmp/gallery 73 --gallery-gate causeway customs watch-roof town
```

[Earlier gate and paving comparison](Gate.md) · [Merchant houses](README.md)
