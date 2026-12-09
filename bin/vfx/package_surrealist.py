#!/usr/bin/env python3
"""Package existing seed-13 density readbacks; no scene export or checkout required.

Input is RGBA16Float, 192x96x160, X fastest. Rows are 1536 bytes and already
256-byte aligned. Only R is composed density; G is a reference lighting guide.
"""
from pathlib import Path
import argparse
import hashlib
import json
import struct

import numpy as np

EXPECTED_COMMIT = "070e97eed4d94c8c06377c2286ce89895d38d696"
CAPTURE_TOOLS = "https://github.com/ramate-io/maybraid/tree/514aeaf01611c3d181e0af722f68ad5599f02fb0/bin/vfx"
ROOT = Path(__file__).resolve().parents[2]
SOURCE_DIMENSIONS = np.array([192, 96, 160])
# These are this delivery's fidelity choices, not requirements of the runtime format.
OUTPUT_DIMENSIONS = np.array([128, 64, 128])
UNION_MARGIN = 0.15  # Authored local units of empty padding around all captured bounds.
FPS = 10.0
FRAME_COUNT = 48
DFD = bytes.fromhex(
    "2c00000000000000020028000100010000000000020000000000000000000fc000000000000080bf0000803f"
)


def validate_capture(readbacks):
    """Check pinned capture identity and every input path before producing files."""
    if not readbacks.is_dir():
        raise ValueError(f"readback directory does not exist: {readbacks}")
    export_file = readbacks / "export.json"
    if not export_file.is_file():
        raise ValueError("missing export.json provenance; see SURREALIST_VOLUME.md for archived capture tools")
    export = json.loads(export_file.read_text())
    expected = dict(
        reference_commit=EXPECTED_COMMIT, mode="sequence",
        source_dimensions=SOURCE_DIMENSIONS.tolist(), source_format="rgba16_float",
        seed=13, settled_frames=12, times=[index / FPS for index in range(1, 47)],
    )
    for key, value in expected.items():
        if export.get(key) != value:
            raise ValueError(f"readbacks do not match the pinned export contract: {key}")
    missing = [
        f"{index:02}.{suffix}" for index in range(1, 47) for suffix in ("json", "rgba16")
        if not (readbacks / f"{index:02}.{suffix}").is_file()
    ]
    if missing:
        raise ValueError("missing sequence samples: " + ", ".join(missing))
    documents = [json.loads((readbacks / f"{index:02}.json").read_text()) for index in range(1, 47)]
    for index, document in enumerate(documents, 1):
        bounds(document, f"sample {index:02}")
        style = np.asarray(document["style"], dtype=float)
        if style.ndim != 1 or style.size < 4 or not np.isfinite(style).all() or style[3] <= 0:
            raise ValueError(f"sample {index:02}: invalid style/extinction metadata")
    return documents


def bounds(document, label):
    lo = np.asarray(document["bounds_min"][:3], dtype=float)
    hi = np.asarray(document["bounds_max"][:3], dtype=float)
    if lo.shape != (3,) or hi.shape != (3,) or not np.isfinite([lo, hi]).all() or not (hi > lo).all():
        raise ValueError(f"{label}: bounds must be finite with positive extent")
    return lo, hi


def read_density(source):
    raw = source.read_bytes()
    expected_bytes = int(np.prod(SOURCE_DIMENSIONS)) * 4 * 2
    if len(raw) != expected_bytes:
        raise ValueError(f"{source.name}: expected {expected_bytes} RGBA16Float bytes, got {len(raw)}")
    field = np.frombuffer(raw, dtype="<f2").reshape(160, 96, 192, 4)[..., 0]
    if not np.isfinite(field).all() or (field < 0).any():
        raise ValueError(f"{source.name}: density must be finite and nonnegative")
    return field


def resample_density(field, points, lo, hi):
    """Trilinear sampling at voxel centers; zero outside the captured bounds."""
    coordinates = (points - lo) / (hi - lo) * SOURCE_DIMENSIONS - 0.5
    inside = np.all((points >= lo) & (points <= hi), axis=1)
    ids = np.flatnonzero(inside)
    coordinates = coordinates[ids]
    lower = np.floor(coordinates).astype(int)
    fraction = coordinates - lower
    values = np.zeros(len(ids))
    # Preserve the original summation/multiplication order for byte-exact rebakes.
    for z in (0, 1):
        for y in (0, 1):
            for x in (0, 1):
                indices = np.clip(lower + [x, y, z], 0, SOURCE_DIMENSIONS - 1)
                values += (
                    field[indices[:, 2], indices[:, 1], indices[:, 0]]
                    * (fraction[:, 0] if x else 1 - fraction[:, 0])
                    * (fraction[:, 1] if y else 1 - fraction[:, 1])
                    * (fraction[:, 2] if z else 1 - fraction[:, 2])
                )
    density = np.zeros(len(points), dtype=np.float32)
    density[ids] = values
    return density


def encode_density(density):
    """One uncompressed R16Float 3D KTX2 level with the existing delivery layout."""
    if not np.isfinite(density).all() or (density < 0).any() or (density > 65504).any():
        raise ValueError("output density must be finite, nonnegative, and representable as R16Float")
    if density.size != int(np.prod(OUTPUT_DIMENSIONS)):
        raise ValueError("output density size does not match the delivery dimensions")
    raw = density.astype("<f2").tobytes()
    header = b"\xabKTX 20\xbb\r\n\x1a\n" + struct.pack(
        "<13I2Q", 76, 2, *OUTPUT_DIMENSIONS.tolist(), 0, 1, 1, 0, 104, len(DFD), 0, 0, 0, 0,
    )
    return header + struct.pack("<3Q", 152, len(raw), len(raw)) + DFD + bytes(4) + raw


def package(readbacks, output):
    documents = validate_capture(readbacks)
    lo = np.min([bounds(document, "sample")[0] for document in documents], axis=0) - UNION_MARGIN
    hi = np.max([bounds(document, "sample")[1] for document in documents], axis=0) + UNION_MARGIN
    spacing = (hi - lo) / OUTPUT_DIMENSIONS
    z, y, x = np.meshgrid(
        np.arange(OUTPUT_DIMENSIONS[2]), np.arange(OUTPUT_DIMENSIONS[1]),
        np.arange(OUTPUT_DIMENSIONS[0]), indexing="ij",
    )
    points = lo + (np.stack([x, y, z], axis=-1).reshape(-1, 3) + 0.5) * spacing
    output.mkdir(parents=True, exist_ok=True)
    hashes, checks = {}, []
    for index in range(FRAME_COUNT):
        density = np.zeros(len(points), dtype=np.float32)
        if 0 < index < FRAME_COUNT - 1:
            source = readbacks / f"{index:02}.rgba16"
            source_lo, source_hi = bounds(documents[index - 1], source.name)
            density = resample_density(read_density(source), points, source_lo, source_hi)
        name = f"frame_{index:02}.ktx2"
        blob = encode_density(density)
        (output / name).write_bytes(blob)
        hashes[name] = hashlib.sha256(blob).hexdigest()
        checks.append(dict(time=index / FPS, mass=float(density.sum() * np.prod(spacing)),
                           maximum=float(density.max())))
    transform = [spacing[0], 0, 0, 0, 0, spacing[1], 0, 0, 0, 0, spacing[2], 0,
                 *(lo + spacing * 0.5), 1]
    manifest = dict(
        schema_version=1, frames=list(hashes), dimensions=OUTPUT_DIMENSIONS.tolist(),
        bounds=dict(min=lo.tolist(), max=hi.tolist()), format="r16_float",
        density_scale=documents[0]["style"][3], index_to_local=transform, fps=FPS,
        end_behavior=dict(mode="hold"),
    )
    provenance = dict(
        reference_commit=EXPECTED_COMMIT, seed=13,
        method="Native composed-field GPU readback, fixed-age snapshots; trilinear resample to common grid. Not Pyro.",
        capture_tools=CAPTURE_TOOLS,
        commands=['python3 bin/vfx/package_surrealist.py "$READBACKS" --output-dir "$ASSETS"',
                  'python3 bin/vfx/check_surrealist.py --assets-dir "$ASSETS"'],
        export_settings=dict(source_dimensions=SOURCE_DIMENSIONS.tolist(),
                             output_dimensions=OUTPUT_DIMENSIONS.tolist(), fps=FPS,
                             union_margin_m=UNION_MARGIN, seed=13, zero_endpoint_frames=[0, 47],
                             interpolation="trilinear"),
        frame_count=FRAME_COUNT, duration_s=4.7,
        decoded_bytes=FRAME_COUNT * int(np.prod(OUTPUT_DIMENSIONS)) * 2,
        disk_bytes=sum((output / name).stat().st_size for name in hashes),
        tint=documents[0]["style"][:3], sha256=hashes, samples=checks,
        source_readback_sha256={path.name: hashlib.sha256(path.read_bytes()).hexdigest()
                                for path in sorted(readbacks.glob("*.rgba16"))},
    )
    (output / "surrealist.volume_flipbook.json").write_text(json.dumps(manifest, indent=2) + "\n")
    (output / "provenance.json").write_text(json.dumps(provenance, indent=2) + "\n")
    return provenance


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("readbacks", type=Path, help="Sequence reader output containing 01..46 JSON/RGBA16 samples")
    parser.add_argument("--output-dir", type=Path, default=ROOT / "maybraid/assets/vfx/surrealist_dust")
    args = parser.parse_args()
    try:
        provenance = package(args.readbacks.expanduser().resolve(), args.output_dir.expanduser().resolve())
    except (ValueError, KeyError, TypeError, OSError, struct.error) as error:
        parser.error(str(error))
    print(json.dumps({key: provenance[key] for key in
                      ("frame_count", "duration_s", "decoded_bytes", "disk_bytes", "tint")}, indent=2))


if __name__ == "__main__":
    main()
