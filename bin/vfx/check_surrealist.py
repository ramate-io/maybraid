#!/usr/bin/env python3
"""Validate the committed density-only delivery. Python 3 and NumPy required."""
from pathlib import Path
import argparse
import hashlib
import json
import struct

import numpy as np
from package_surrealist import EXPECTED_COMMIT

ROOT = Path(__file__).resolve().parents[2]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def validate(assets):
    manifest = json.loads((assets / "surrealist.volume_flipbook.json").read_text())
    provenance = json.loads((assets / "provenance.json").read_text())
    require(provenance["reference_commit"] == EXPECTED_COMMIT, "unexpected reference commit")
    frames = [f"frame_{index:02}.ktx2" for index in range(48)]
    require(manifest["frames"] == frames, "expected the ordered 48-frame sequence")
    require(manifest["dimensions"] == [128, 64, 128], "unexpected voxel dimensions")
    require(manifest["fps"] == 10.0 and manifest["format"] == "r16_float", "unexpected timing or format")
    require(provenance["decoded_bytes"] == 100663296, "expected 96 MiB decoded density")
    lo = np.array(manifest["bounds"]["min"])
    hi = np.array(manifest["bounds"]["max"])
    require(np.isfinite([lo, hi]).all() and (hi > lo).all(), "invalid spatial bounds")
    spacing = (hi - lo) / np.array([128, 64, 128])
    transform = np.diag([*spacing, 1.0])
    transform[:3, 3] = lo + spacing * 0.5
    require(np.allclose(np.array(manifest["index_to_local"]).reshape(4, 4).T, transform),
            "voxel-center transform does not match bounds")
    for index, name in enumerate(frames):
        data = (assets / name).read_bytes()
        require(hashlib.sha256(data).hexdigest() == provenance["sha256"][name], f"hash mismatch: {name}")
        require(data[:12] == b"\xabKTX 20\xbb\r\n\x1a\n", f"invalid KTX2 signature: {name}")
        require(struct.unpack_from("<9I", data, 12) == (76, 2, 128, 64, 128, 0, 1, 1, 0), f"invalid KTX2 format: {name}")
        require(len(data) == 152 + 128 * 64 * 128 * 2, f"invalid payload length: {name}")
        require(struct.unpack_from("<3Q", data, 80) == (152, 2097152, 2097152), f"invalid level index: {name}")
        field = np.frombuffer(data[152:], dtype="<f2").reshape(128, 64, 128)
        require(np.isfinite(field).all() and (field >= 0).all(), f"invalid density: {name}")
        require(not field[[0, -1], :, :].any() and not field[:, :, [0, -1]].any(), f"missing X/Z padding: {name}")
        if index in (0, 47):
            require(not field.any(), f"nonempty endpoint: {name}")
    return dict(frames=48, decoded_bytes=provenance["decoded_bytes"], hashes_verified=True,
                finite_nonnegative_density=True, zero_endpoint_frames=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--assets-dir", type=Path, default=ROOT / "maybraid/assets/vfx/surrealist_dust")
    args = parser.parse_args()
    try:
        print(json.dumps(validate(args.assets_dir.expanduser().resolve()), indent=2))
    except (ValueError, KeyError, OSError, struct.error) as error:
        parser.error(str(error))


if __name__ == "__main__":
    main()
