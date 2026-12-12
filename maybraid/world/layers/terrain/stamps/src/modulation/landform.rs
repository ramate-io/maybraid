//! Compact, overlapping regional shoulders without additive overlap spikes.

use bevy_math::Vec2;

/// One elliptical influence kernel, not an independently visible landform.
#[derive(Debug, Clone)]
pub struct LandformLobe {
	pub center: Vec2,
	pub radii: Vec2,
	pub axis: Vec2,
	/// Fraction of the radius occupied by a comparatively level interior.
	pub core: f32,
	pub level: f32,
	pub tilt: Vec2,
}

impl LandformLobe {
	pub fn weight(&self, p: Vec2) -> f32 {
		let d = p - self.center;
		let local = Vec2::new(d.dot(self.axis), d.dot(Vec2::new(-self.axis.y, self.axis.x)));
		let radius = (local / self.radii.max(Vec2::splat(1.0))).length();
		let t = ((radius - self.core.clamp(0.0, 0.8)) / (1.0 - self.core.clamp(0.0, 0.8)))
			.clamp(0.0, 1.0);
		// Quintic: value, slope and curvature match both the interior and exterior.
		1.0 - t * t * t * (10.0 + t * (-15.0 + 6.0 * t))
	}
}

/// Union coverage with normalized targets: overlapping shoulders blend, rather
/// than multiplying existing relief or summing several complete mountain lifts.
#[derive(Debug, Clone)]
pub struct LandformEnvelopeModulation {
	pub lobes: Vec<LandformLobe>,
	/// 1 retains incoming relief (a range); lower values compress a plain/cap.
	pub retained_relief: f32,
}

impl LandformEnvelopeModulation {
	pub fn modify_elevation(&self, elevation: f32, x: f32, z: f32) -> f32 {
		let p = Vec2::new(x, z);
		let mut exterior = 1.0;
		let mut total = 0.0;
		let mut target = 0.0;
		for lobe in &self.lobes {
			let weight = lobe.weight(p);
			if weight <= 0.0 {
				continue;
			}
			exterior *= 1.0 - weight;
			total += weight;
			target += weight * (lobe.level + lobe.tilt.dot(p - lobe.center));
		}
		if total <= 0.0 {
			return elevation;
		}
		let coverage = 1.0 - exterior;
		elevation + coverage * (target / total + (self.retained_relief - 1.0) * elevation)
	}
}

#[cfg(test)]
mod tests {
	use crate::modulation::landform::*;

	#[test]
	fn overlapping_shoulders_do_not_stack_and_join_with_zero_slope() {
		let lobe = LandformLobe {
			center: Vec2::ZERO,
			radii: Vec2::splat(1000.0),
			axis: Vec2::X,
			core: 0.2,
			level: 600.0,
			tilt: Vec2::ZERO,
		};
		let cap =
			LandformEnvelopeModulation { lobes: vec![lobe.clone(), lobe], retained_relief: 0.2 };
		assert_eq!(cap.modify_elevation(100.0, 0.0, 0.0), 620.0);
		assert_eq!(cap.modify_elevation(100.0, 1000.0, 0.0), 100.0);
		assert_eq!(cap.modify_elevation(100.0, 1001.0, 0.0), 100.0);
		let edge_rise = cap.modify_elevation(100.0, 999.0, 0.0) - 100.0;
		assert!(
			edge_rise.abs() < 0.001,
			"foot must meet incoming terrain without a slope step: {edge_rise}"
		);
	}
}

#[cfg(test)]
mod detail_regressions {
	use crate::{
		CellDomainMask, RuggedMassif, RuggedMassifParams, StampModulation, TerrainCharacterField,
	};
	use bevy_math::Vec2;
	use procedural_common::Bounds2;

	#[test]
	fn a_massif_has_the_same_local_detail_on_low_and_high_regional_datums() {
		let bounds = Bounds2::from_xz(0.0, 0.0, 320.0, 320.0);
		let massif = RuggedMassif::from_bounds(bounds, 42, RuggedMassifParams::default());
		let on_datum = |datum| StampModulation::CellBound {
			domain: CellDomainMask::new(bounds, 80.0),
			inner: Box::new(StampModulation::CharacterBound {
				field: TerrainCharacterField::new(42),
				center: Vec2::splat(160.0),
				axis: Vec2::X,
				datum,
				displacement_budget: 17.6,
				inner: Box::new(StampModulation::Sequence(massif.stamp.modulations.clone())),
			}),
		};
		let low = on_datum(0.0);
		let high = on_datum(1400.0);
		let mut peak_delta = 0.0_f32;
		for iz in 0..=32 {
			for ix in 0..=32 {
				let x = ix as f32 * 10.0;
				let z = iz as f32 * 10.0;
				let terrain = 20.0 + x * 0.03;
				let low_delta = low.modify_elevation(terrain, x, z) - terrain;
				let high_delta = high.modify_elevation(terrain + 1400.0, x, z) - terrain - 1400.0;
				assert!((low_delta-high_delta).abs() < 0.0003,
					"local detail must not grow with absolute altitude: {low_delta} vs {high_delta}");
				peak_delta = peak_delta.max(low_delta.abs());
			}
		}
		assert!(peak_delta > 1.0, "regression must exercise actual massif detail");
		assert_eq!(high.modify_elevation(1440.0, -0.01, 160.0), 1440.0);
		assert_eq!(high.modify_elevation(1440.0, 320.01, 160.0), 1440.0);
	}
}
