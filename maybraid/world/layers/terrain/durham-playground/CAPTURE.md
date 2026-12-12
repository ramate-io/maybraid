# Water capture controls

Run the existing `capture` command with optional authored swell vectors and a
current override. Omitting these options keeps the material defaults. All values
and the command line are recorded in the output directory's `settings.txt`.

```sh
cargo run -p durham-playground -- capture \
  --seed 42 --camera 14735 -337 25845 --target 14743 -348.56 25824 \
  --swell 1 0 0.6 64 5 0 \
  --swell 0.3 1 0.25 120 3 1.57 \
  --current 2 -0.5 --current-lines 0.35 --flow 1 \
  --frames 90 --fps 30 --time 2 --output captures/authored-water
```

`--swell DX DZ AMPLITUDE_M WAVELENGTH_M SPEED_MPS PHASE_RAD` accepts exactly six
values per occurrence and may be repeated up to four times. Specifying any swell
replaces the default swell set. Directions are world XZ vectors; active swells
require a nonzero direction, normalized by the material. Amplitude must be 0–2 m,
wavelength at least 1 m, and signed speed within ±100 m/s. Phase is in radians.
All values must be finite. Short wavelengths become filtered shading where the
terrain lattice cannot resolve their displacement.

`--wind` is a nonnegative global amplitude multiplier for the default or authored
swells. The scaled amplitudes must also satisfy the material's 2 m limit. Use
`--wind 0` to disable swell motion while inspecting currents and contact ripples.
Frozen screenshot-readback frames do not compound this multiplier.

`--current VX VZ` replaces the inherited hydraulic velocity with a world XZ vector
in metres per second; its magnitude must be at most 64 m/s. Omit it to retain the
generated current. `--current 0 0` explicitly makes the visual current still.
`--current-lines STRENGTH` sets the current-line strength within 0–1, with or
without an override. The final velocity is the inherited or overridden current
multiplied by `--flow`. Include `--flow 1` explicitly when testing currents:
`--flow 0` suppresses them even when `--current` is nonzero. A copied still-water
capture command may retain that zero multiplier.

For a current-only control, use `--wind 0 --flow 1 --current 1 0 --current-lines 0.35`
with the same camera and seed. To inspect generated current instead, use
`--wind 0 --flow 1 --current-lines 0.35` and omit `--current`. These controls affect
water presentation, not swimming physics or the resting hydraulic surface.

Use `--water-debug 2` for normals, `--water-debug 3` for foam, and
`--water-debug 4` for current direction and speed. Keep seed, camera, time,
resolution, cell size and mesh resolution identical when comparing settings.

For contact ripples, add a scripted capsule using `--actor X Y Z` and
`--actor-end X Y Z`. `--actor-motion-frames N` stops its travel before the full
`--frames` sequence ends so the remaining frames capture ripple decay. The capsule
center must place its 1.8 m hull through an actual generated water surface.
`interaction-stats.txt` records contact emissions, active uploads and CPU cost;
check it alongside the images rather than inferring emission from actor motion.

The example coordinates are a repeatable seed-42 capture location, not a guarantee
that other seeds or generation settings have water at the same elevation. See
[README.md](README.md) for generation, settling, software-rendering and output
details.
