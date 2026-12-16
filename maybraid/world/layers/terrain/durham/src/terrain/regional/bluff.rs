//! Exposure of resistant beds on regional landforms.

use std::ops::Range;
use std::sync::Arc;
use terrain_stamps::{LandformBluff, RegionNoise};

/// Coverage is measured up the existing shoulder. At the default scale,
/// these bands concentrate roughly 150–210 m of rise into tens of metres
/// of run. The plateau's narrower shoulder needs a wider coverage band.
pub(super) struct BluffProfile {
	face: Range<f32>,
	rise_fraction: f32,
	salt: u32,
}

impl BluffProfile {
	pub(super) const PLATEAU: Self = Self { face: 0.64..0.68, rise_fraction: 0.32, salt: 160 };
	pub(super) const RANGE: Self = Self { face: 0.45..0.48, rise_fraction: 0.16, salt: 170 };

	pub(super) fn build(self, seed: u32, size: f32) -> Arc<LandformBluff> {
		// Scale wavelengths with the shoulder to keep contour displacement
		// gentle even on smaller regions. Exposure has its own longer wavelength
		// so a face can run around several headlands before weathering away.
		const HEADLAND_SPACING: f32 = 0.035;
		const HEADLAND_WARP: f32 = 0.095;
		const OUTCROP_SPACING: f32 = 0.005;
		const OUTCROP_WARP: f32 = 0.012;
		const EXPOSURE_SPACING: f32 = 0.055;
		let noise = |channel, spacing, amplitude| {
			RegionNoise::from_seed(
				seed.wrapping_add(self.salt).wrapping_add(channel),
				1.0 / (spacing * size),
				amplitude,
			)
		};
		Arc::new(LandformBluff {
			face: self.face,
			rise_fraction: self.rise_fraction,
			warp: [
				noise(0, HEADLAND_SPACING, HEADLAND_WARP),
				noise(1, OUTCROP_SPACING, OUTCROP_WARP),
			],
			exposure: noise(2, EXPOSURE_SPACING, 1.0),
			exposure_thresholds: -0.08..0.28,
		})
	}
}
