# Surrealist density delivery

This leaf preserves the 48 density textures and volume manifest from
[mosb2bls's #1664](https://github.com/ramate-io/maybraid/pull/1664), commit
`514aeaf01611c3d181e0af722f68ad5599f02fb0`. They use the existing
`.volume_flipbook.json`/R16Float KTX2 format and the shared unlit volume renderer.

The asset is the **whole baked rolling cloud**, not independently movable puffs.
It is the original seed-13 performance: 4.7 seconds at 10 Hz, 48 frames of
128×64×128 voxels, X fastest, with empty first/last frames. Its decoded texture
footprint is **96 MiB** (100,663,296 bytes), shared across instances. Root and local
transforms, playback, tint, opacity, and extinction can vary; the internal fluid
motion cannot respond to runtime obstacles or a different seed. Rust composes the
grains separately using shared particle bursts. No particle tracks are packaged.

## Current tools

Only local packaging and delivery validation remain in this leaf. Both require
Python 3 and NumPy:

```sh
python3 bin/vfx/check_surrealist.py
python3 -m unittest discover -s bin/vfx -p test_package_surrealist.py
cargo test -p maybraid-vfx --test surrealist_volume
python3 bin/vfx/package_surrealist.py "$READBACKS" --output-dir "$ASSETS"
python3 bin/vfx/check_surrealist.py --assets-dir "$ASSETS"
```

`package_surrealist.py` accepts the existing reference capture contract:
`export.json`, `01.json`..`46.json`, and matching `.rgba16` files. It extracts
composed density from R of the 192×96×160 RGBA16Float fields (not the G lighting
guide), resamples to the delivery's 128×64×128 common grid with a 0.15-local-unit margin, and emits only density
textures, the existing manifest, and provenance. It is source-specific migration
packaging, not a new general export format. The grid dimensions and padding are
choices for this capture, not universal sampling constants or renderer requirements. It never emits Rust, layers, material
settings, or grain records.

`check_surrealist.py` verifies the ordered sequence, dimensions/timing, bounds and
voxel-center transform, original frame hashes, KTX2 layout, finite nonnegative
density, X/Z padding, and empty endpoints. Checks run without a source checkout,
display, renderer, or historical capture. Texture bytes are unchanged from #1664.

## Archived capture provenance

The one-off scene capture/build/readback helpers remain available at their
[original immutable commit](https://github.com/ramate-io/maybraid/tree/514aeaf01611c3d181e0af722f68ad5599f02fb0/bin/vfx).
They are deliberately not copied into this leaf or the common foundation:

- [Capture driver](https://github.com/ramate-io/maybraid/blob/514aeaf01611c3d181e0af722f68ad5599f02fb0/bin/vfx/run_reference_export.py), its reference validation helper, and native sequence reader produced the original field snapshots.
- [Comparison checker](https://github.com/ramate-io/maybraid/blob/514aeaf01611c3d181e0af722f68ad5599f02fb0/bin/vfx/check_surrealist.py) and native comparison reader support historical resampling/fidelity investigation.

Those tools require the pinned procedural reference checkout
`070e97eed4d94c8c06377c2286ce89895d38d696` and a GPU backend/display. Historical
commands and source-readback hashes remain in `provenance.json`; its
`capture_tools` link identifies where those commands live. No reference checkout
or capture is fetched by a normal build. The source capture was not rerun during
this extraction.

The original resolution is a fidelity baseline for review, not an established
production memory budget. Compare reduced dimensions/frame rate against it before
changing the delivery. File compression does not reduce decoded GPU texture size.
