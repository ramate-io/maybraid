# Bikanwarda attacks

Authored Parade, God Beam, and Bray recipes for
[#1119](https://github.com/ramate-io/maybraid/issues/1119). Gameplay is the
reusable [`attacks`](../README.md) crate
([#1147](https://github.com/ramate-io/maybraid/pull/1147)). This crate does not
fork that API and does not register into Self / `maybraid-world`.

```text
Encounter / summon
    BeginAttack(bikanwarda.parade | god_beam | bray)
        │
        ▼
attacks runtime          this crate
 windup → execute ──► Parade sequencer (emission blasts)
        │             presentation adapter → lane cues (always)
        │             optional placeholder meshes (debug)
        ▼
   damage::Hit            VFX / animation / rumble subscribers
```

Summoned Ward / Enraged forms ([#1106](https://github.com/ramate-io/maybraid/issues/1106),
 [#1137](https://github.com/ramate-io/maybraid/issues/1137)) use compact catalog
definitions for the same moves. Victim policy is `BeginAttack::allies` plus the
authored `FriendlyFire::ExcludeOwnerAndAllies`. Form selection and ally lists live in
[`bikanwarda-lubikan`](../../lubikans/bikanwarda/README.md); this crate stays
Self-free.

## Attack tuning

The chained encounter chooses among ready moves and avoids repeating the last
move when another is available. Bikanwarda rears and plants its forelimbs before
Bray travels 26 m from the animated mouth. Parade starts below the moving head
and covers 24.5 m with eight successive blasts, each with a 7.65 m radius and
damage falloff to the edge. God Beam locks its warning footprint before a
2.8 s lightning column strikes.

[`BikanwardaAttackParams`](src/params.rs) defines the encounter and compact
summon profiles. The reusable attacks runtime owns interruption and damage.

## Presentation adapter

[`presentation_adapter_plugin`](src/adapter.rs) maps [`AttackPresentationEvent`](../src/presentation.rs)
to stable cues. The consumer modules connect these cues to the installed presentation providers:

| Cue | Consumer |
| --- | --- |
| [`ParadeExplosionCue`](src/cues.rs) | `maybraid-vfx` `fiery_explosion` via [`consumers::parade_vfx`](src/consumers/parade_vfx.rs) |
| [`SpatialRumbleCue`](src/cues.rs) / [`ImpactCue`](src/cues.rs) | [`maybraid-spatial-rumble`](../../spatial-rumble/lib) via [`consumers::rumble`](src/consumers/rumble.rs) |
| [`BrayAnimationCue`](src/cues.rs) | `AnimClip::epiphant_bray` via [`consumers::bray_animation`](src/consumers/bray_animation.rs) ([#1141](https://github.com/ramate-io/maybraid/pull/1141)) |
| mouth / [`BikanwardaMouthSocket`](src/presentation.rs) | [`sample_bray_mouth_emit`](../../world/layers/mobs/characters/motion/src/mouth_emit.rs) via [`consumers::mouth_emit`](src/consumers/mouth_emit.rs) |
| [`GodBeamVfxCue`](src/cues.rs) / [`SonicWaveVfxCue`](src/cues.rs) | Ground warning, active God Beam column, and expanding sonic wave trail via [`consumers::driven_vfx`](src/consumers/driven_vfx.rs) |
| Attack phases and Parade strikes | Spatial clips via [`consumers::sound`](src/consumers/sound.rs) |
| [`EyeGlowCue`](src/cues.rs) | [`PendingEyeGlow`](src/consumers/eye_glow.rs) until `eye-glow` + [#1152](https://github.com/ramate-io/maybraid/pull/1152) |

Enable [`BikanwardaPresentationConsumersPlugin`](src/consumers.rs) (on by default via `presentation-consumers` feature). Gameplay does not need combat HUD.

[`placeholder_presentation_plugin`](src/presentation.rs) (eye spheres, head flick) is
**opt-in** via `BikanwardaAttacksPlugin { placeholders: true }`.

```shell
cargo test -p bikanwarda-attacks --all-targets
cargo run -p bikanwarda-attacks-playground
```

Headless capture (Bevy `Screenshot` readback; X11 `scrot` of lavapipe stays black):

```shell
cargo build -p bikanwarda-attacks-playground
xvfb-run -a -s "-screen 0 1280x720x24" maybraid/attacks/bikanwarda/preview/capture.sh
```

### Live attack presentation

Bray follows the animated mouth socket and leaves a traveling sonic trail. Parade
fits its blast line to collision support near the encounter and emits each blast's
sound at the strike position. God Beam shows its ground warning before activating
its pulsing lightning column. Spatial cues follow the attacks' lifetime. Eye-glow requests retain
`PendingEyeGlow` until an eye-glow provider is installed.
