# Layer composition and motion

A recipe combines a part's asset reference and typed appearance with a layer's
placement, timing, and optional transform motion. The same methods work for an
ordinary mesh, a capture-plane flipbook, or an animated density volume:

```rust
let motion = LayerMotion {
    displacement: Vec3::X * 0.7,
    travel: ScalarCurve::ease_out(0.0, 1.0),
    scale: ScalarCurve::smooth(0.1, 1.0).during(0.0, 0.3),
    yaw: ScalarCurve::linear(0.0, 0.2),
};
let layers = layer.into_group()
    .repeated(8)
    .staggered(0.025)
    .radial(0.15)
    .varied(LayerVariation {
        translation: Vec3::splat(0.02),
        yaw: 0.15,
        scale: 0.1,
        delay: 0.01,
    })
    .with_motion(motion);
```

`repeated(n)` means **n copies of the entire source group**, in order; the output
is bounded to 256 layers. Zero copies produce an empty group. `staggered(seconds)`
adds the flattened layer index times the interval to each existing delay.
`radial(radius)` distributes those layers evenly around Y, rotates their existing
poses, and makes each local +X axis point outward. Its angle convention is
`Quat::from_rotation_y(-TAU * index / count)`.

Displacement follows the layer's authored rotation, measured in parent-local
length units. A narrow mesh does not travel less far merely because its geometry
has a smaller X scale. Animated yaw changes the displayed orientation without
steering that displacement. The root's ECS transform applies to everything once.

Helpers act in call order. For example, `radial(0.2).translated(center)` moves the
whole ring to `center`; translating first changes the offsets that radial rotates.
`scaled(s)` scales placement, displacement, variation offsets, and geometry together.
An individual layer's `with_scale(s)` changes its geometry only. Calling
`with_motion` or `varied` replaces that description on every current layer.

## Normalized curves and typed appearance

`ScalarCurve { from, to, start, end, easing }` holds its endpoints outside the
normalized `[start, end]` interval. A zero-width interval is a step. The supported
interpolation formulas are linear, cubic smoothstep, and cubic ease-out. Invalid
values are made finite and intervals are bounded to `[0, 1]`.

The curve's input comes from **the realized part's age divided by its actual
lifetime**, not the root's planned duration. Delayed loading therefore cannot skip
the beginning of a scale or fade. Transform evaluation is absolute from the
stored authored pose; pause, repeated evaluation, stepping, and reset do not
accumulate transforms. Phase zero is installed at realization, before readiness
and transform propagation, so once-burst emitters use the intended initial pose.
Emitter ages remain zero until the root gate opens and the burst is released.

Appearance curves are exposed only on the parts that support them:

```rust
MeshPart::new(mesh, 1.2)
    .with_surface(surface)
    .with_dissolve_curve(ScalarCurve::smooth(0.0, 1.0).during(0.6, 1.0));

VolumeFlipbookPart::new(volume_path)
    .with_opacity(0.8)
    .with_opacity_curve(ScalarCurve::linear(1.0, 0.0).during(0.7, 1.0));
```

Flipbook cards also accept `with_opacity_curve`. These opacity curves multiply
the authored opacity and asset fade, recomputed from the baseline every frame.
Mesh dissolution stays distinct from transparent opacity. None of these controls
changes the internal evolution of a baked density sequence.

## Seeded variation and lifecycle

`LayerVariation` uses symmetric translation/yaw/relative-scale/delay jitter. It is
sampled once from the resolved `VfxSpawn` seed and the flattened layer index,
before layers are divided into immediate and delayed schedules. Equal seeds
reproduce placement and delays; separate layers receive separate streams. Recipe
definitions remain immutable. Negative/invalid jitter extents become zero, scale
variation is bounded below one, and resulting delays cannot be negative.

Legacy mesh clusters keep their existing child clocks; opted-in outer motion reads
those clocks and freezes the maximum lifetime when ready. It never adds a second
ticking clock. For globally simulated particles, layer motion moves the emitter,
not particles that have already been emitted.

These are per-spawn descriptions, not live bindings to a recipe component. Normal
root placement and playground playback controls remain available. Cancellation
removes pending and realized children through the existing ownership hierarchy.

## Execution and profiling

Motion is an analytic description, independent of its execution backend. The
current runtime evaluates curves once per animated layer on the CPU and updates
its ECS transform; opacity and dissolve curves also use the existing part clocks.
This preserves hierarchy and moving-emitter semantics. Particle simulation already
runs on the GPU through Hanabi. Rust authoring does not require CPU execution.

Shared GPU evaluation for visual-only layers is deferred until measurements justify
the bounds, shader, and transform integration work. The load-test plan is tracked in
[#1687](https://github.com/ramate-io/maybraid/issues/1687); recipes should not acquire
CPU/GPU part variants.

## Playground representation comparison

The example uses a generated sphere and the existing tiny animated-volume fixture;
it imports no production artwork and adds no named effect renderer:

```sh
cargo run -p vfx-playground -- show motion-mesh --seed 13
cargo run -p vfx-playground -- show motion-volume --seed 13
```

Both use the same repeat, stagger, radial placement, jitter, travel, scale, and yaw
configuration. The mesh dissolves while the volume fades. Existing pause, step,
reset, solo/mute, and cancellation commands apply to both.
