"""Numeric and container checks for the density-only migration packer."""
from pathlib import Path
import json
import tempfile
import unittest

import numpy as np
import package_surrealist as packer


class SurrealistPackagingTests(unittest.TestCase):
    def test_resampling_preserves_axis_order_linear_field_and_empty_padding(self):
        # Binary-exact voxel values avoid half-float quantization obscuring interpolation.
        x = np.arange(192)[None, None, :]
        y = np.arange(96)[None, :, None]
        z = np.arange(160)[:, None, None]
        field = (x / 16 + y / 8 + z / 4).astype("<f2")
        lo, hi = np.array([-2.0, -1.0, 0.0]), np.array([2.0, 3.0, 5.0])
        coordinates = np.array([[4.25, 3.5, 2.75], [100.5, 50.25, 80.75], [0, 0, 0]])
        points = lo + (coordinates + 0.5) / packer.SOURCE_DIMENSIONS * (hi - lo)
        points = np.concatenate([points, [lo - 0.001, hi + 0.001]])
        actual = packer.resample_density(field, points, lo, hi)
        expected = np.concatenate([coordinates @ np.array([1 / 16, 1 / 8, 1 / 4]), [0, 0]])
        np.testing.assert_allclose(actual, expected.astype(np.float32), rtol=1e-7, atol=1e-7)

    def test_empty_endpoint_encoding_is_byte_identical_to_original_delivery(self):
        density = np.zeros(int(np.prod(packer.OUTPUT_DIMENSIONS)), dtype=np.float32)
        original = packer.ROOT / "maybraid/assets/vfx/surrealist_dust/frame_00.ktx2"
        self.assertEqual(packer.encode_density(density), original.read_bytes())

    def test_input_errors_are_explicit(self):
        for value in (-1.0, float("nan"), float("inf"), 65505.0):
            with self.assertRaisesRegex(ValueError, "representable"):
                packer.encode_density(np.array([value]))
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with self.assertRaisesRegex(ValueError, "export.json"):
                packer.validate_capture(root)
            (root / "export.json").write_text(json.dumps({"reference_commit": "wrong"}))
            with self.assertRaisesRegex(ValueError, "reference_commit"):
                packer.validate_capture(root)
            source = root / "01.rgba16"
            source.write_bytes(b"bad length")
            with self.assertRaisesRegex(ValueError, "expected .* bytes"):
                packer.read_density(source)


if __name__ == "__main__":
    unittest.main()
