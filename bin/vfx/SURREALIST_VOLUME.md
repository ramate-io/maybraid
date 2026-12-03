# Surrealist density reference

This extraction preserves the 48 density textures from
[mosb2bls's #1664](https://github.com/ramate-io/maybraid/pull/1664), commit
`514aeaf01611c3d181e0af722f68ad5599f02fb0`. It supplies one animated density
asset to #1662's existing volume renderer. Rust recipes own composition,
placement, appearance, and particles. No grain tables or Rust code are generated
by the packer.

## Review the asset

```sh
python3 bin/vfx/check_surrealist.py
cargo test -p maybraid-vfx --test surrealist_volume
cargo run -p vfx-playground --example surrealist_volume -- show surrealist-volume
```

The example contains density only and uses the existing unlit renderer. Its
console supports orbit, pause, step, reset, reload, and the layer inspector.
The ordinary playground does not load this asset unless an effect references it.

The sequence is a seed-13 reference performance lasting 4.7 seconds at 10 Hz.
Each frame contains `128 × 64 × 128` R16Float voxels, X fastest. The 48 frames
consume **96 MiB decoded** (100,663,296 bytes), shared across instances; texture
containers occupy 100,670,592 bytes. Frames 0 and 47 are empty. Temporal
interpolation preserves transitions but cannot add new fluid dynamics.

This is the original fidelity baseline, not a claim that the size is optimal.
Review lower spatial resolution, lower frame rate, or a different storage layout
against this baseline before choosing production budgets. Zstandard reduces
transfer/storage size, not the decoded texture footprint. The runtime currently
loads all frames and binds only the two frames needed by each instance.

## Reproduce the migration

Python 3 with NumPy packages the captured field. Rust/Cargo and a working GPU
backend/display are needed only to recapture the original effect. Prepare a
separate checkout of reference commit
`070e97eed4d94c8c06377c2286ce89895d38d696`; the scripts verify its HEAD and do not
edit its source files. Cargo may write build artifacts. These source-specific
readers are migration tools, not dependencies of ordinary builds or new recipes.

```sh
python3 bin/vfx/run_reference_export.py --reference-checkout "$REFERENCE" --validate-only --output "$READBACKS"
python3 bin/vfx/run_reference_export.py --reference-checkout "$REFERENCE" --output "$READBACKS"
python3 bin/vfx/package_surrealist.py "$READBACKS" --output-dir "$ASSETS"
python3 bin/vfx/check_surrealist.py --assets-dir "$ASSETS"
```

`run_reference_export.py` builds the pinned reference and links the sequence
reader using Cargo's reported artifacts. `surrealist_reference.py` validates the
checkout. `combined_reference_args.rs` parses paths for both native readers.
`package_surrealist.py` resamples the captured R density channel from
192×96×160 RGBA16Float into a fixed common grid with a 0.15-unit margin, then
writes KTX2, the volume manifest, and provenance. The source G lighting guide
is not treated as density. Export metadata is required to guard the pinned
capture contract; packaging does not author layers, materials, or particles.

For an independent numeric comparison, capture the three comparison snapshots:

```sh
python3 bin/vfx/run_reference_export.py --reference-checkout "$REFERENCE" --compare --output "$COMPARISON"
python3 bin/vfx/check_surrealist.py --assets-dir "$ASSETS" --readbacks "$READBACKS" --comparison-readbacks "$COMPARISON" --report target/surrealist-validation.json
```

The checker always verifies frame hashes, KTX layout, finite nonnegative density,
boundary padding and empty endpoints. With both readback directories it also
checks identical reference snapshots and reports density resampling error.
Re-exported provenance may contain additional metadata; texture hashes are the
reproduction contract. Hardware rendering performance must be measured on the
target device; asset checks alone provide no performance measurement.
