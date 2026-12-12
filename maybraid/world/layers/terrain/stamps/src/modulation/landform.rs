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

/// A sharper summit cross-section carried by the same regional spine as its
/// broad shoulders. The spine is ordered along its endpoint axis. Levels describe
/// relative lift; a low lift does not guarantee a pass in the composed terrain.
#[derive(Clone)]
pub struct LandformCrest {
	pub path: Vec<Vec2>,
	pub levels: Vec<f32>,
	pub half_width: f32,
}

impl std::fmt::Debug for LandformCrest {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("LandformCrest")
			.field("curve_revision", &1_u32)
			.field("path", &self.path)
			.field("levels", &self.levels)
			.field("half_width", &self.half_width)
			.finish()
	}
}

impl LandformCrest {
	pub fn height_at(&self, p: Vec2) -> f32 {
		let n = self.path.len().min(self.levels.len());
		if n < 2 {
			return 0.0;
		}
		let axis = (self.path[n - 1] - self.path[0]).normalize_or_zero();
		let across = Vec2::new(-axis.y, axis.x);
		let query = (p - self.path[0]).dot(axis);
		// Use one continuous longitudinal parameter instead of changing nearest
		// segment ownership across a bend. No allocation or iterative curve solve.
		for i in 0..n - 1 {
			let start = (self.path[i] - self.path[0]).dot(axis);
			let end = (self.path[i + 1] - self.path[0]).dot(axis);
			if query < start || query > end || end - start <= 1e-6 {
				continue;
			}
			let length = end - start;
			let t = (query - start) / length;
			let lateral = |j: usize| (self.path[j] - self.path[0]).dot(across);
			let tangent = |j: usize| {
				let lo = j.saturating_sub(1);
				let hi = (j + 1).min(n - 1);
				let span = self.path[hi] - self.path[lo];
				span.dot(across) / span.dot(axis).max(1e-6)
			};
			let a = lateral(i);
			let b = lateral(i + 1);
			let ma = tangent(i) * length;
			let mb = tangent(i + 1) * length;
			let t2 = t * t;
			let t3 = t2 * t;
			let center = (2.0 * t3 - 3.0 * t2 + 1.0) * a
				+ (t3 - 2.0 * t2 + t) * ma
				+ (-2.0 * t3 + 3.0 * t2) * b
				+ (t3 - t2) * mb;
			// Measure width across the fixed longitudinal axis. Using the local
			// tangent to rescale it would introduce curvature-dependent width
			// changes at spline knots. The axis remains sharp but continuously curved.
			let distance = ((p - self.path[0]).dot(across) - center).abs();
			let side = (1.0 - distance / self.half_width.max(1.0)).clamp(0.0, 1.0);
			let blend = t2 * (3.0 - 2.0 * t);
			let lift = (self.levels[i] + (self.levels[i + 1] - self.levels[i]) * blend).max(0.0);
			return lift * side * side;
		}
		0.0
	}
}

/// Union coverage with normalized targets: overlapping shoulders blend, rather
/// than multiplying existing relief or summing several complete mountain lifts.
#[derive(Debug, Clone)]
pub struct LandformEnvelopeModulation {
	pub lobes: Vec<LandformLobe>,
	/// 1 retains incoming relief (a range); lower values compress a plain/cap.
	pub retained_relief: f32,
	pub crest: Option<LandformCrest>,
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
		let broad = if total > 0.0 {
			let coverage = 1.0 - exterior;
			elevation + coverage * (target / total + (self.retained_relief - 1.0) * elevation)
		} else {
			elevation
		};
		broad + self.crest.as_ref().map_or(0.0, |crest| crest.height_at(p))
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
		let cap = LandformEnvelopeModulation {
			lobes: vec![lobe.clone(), lobe],
			retained_relief: 0.2,
			crest: None,
		};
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
				strength_floor: 0.0,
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

#[cfg(test)]
mod crest_tests {
	use crate::modulation::landform::*;

	#[test]
	fn bent_crest_has_no_height_jump_or_straight_segment_corner() {
		let crest = LandformCrest {
			path: vec![
				Vec2::new(0.0, 0.0),
				Vec2::new(300.0, 1000.0),
				Vec2::new(-200.0, 2000.0),
				Vec2::new(0.0, 3000.0),
			],
			levels: vec![0.0, 300.0, 80.0, 0.0],
			half_width: 700.0,
		};
		// Probe both flanks through an authored bend. A ten-centimetre step
		// must not select a different distant grade or create a vertical seam.
		for x in [-100.0, 100.0, 500.0, 700.0] {
			let left = crest.height_at(Vec2::new(x, 999.9));
			let center = crest.height_at(Vec2::new(x, 1000.0));
			let right = crest.height_at(Vec2::new(x, 1000.1));
			assert!((right - left).abs() < 0.1, "height jump at bend: {x}");
			assert!((right - 2.0 * center + left).abs() < 0.001, "flank slope jumps at bend: {x}");
		}
		// The cubic passes outside the straight chord at this midpoint. A
		// peak remaining on the chord would reproduce the faceted blade.
		assert!(
			crest.height_at(Vec2::new(200.0, 500.0))
				> crest.height_at(Vec2::new(150.0, 500.0)) + 10.0
		);
	}

	#[test]
	fn summit_retains_a_sharp_axis_and_lower_lift_at_a_notch_without_edge_wall() {
		let crest = LandformCrest {
			path: vec![
				Vec2::new(0.0, 0.0),
				Vec2::new(0.0, 1000.0),
				Vec2::new(0.0, 2000.0),
				Vec2::new(0.0, 3000.0),
				Vec2::new(0.0, 4000.0),
			],
			levels: vec![0.0, 300.0, 75.0, 320.0, 0.0],
			half_width: 700.0,
		};
		let summit = crest.height_at(Vec2::new(0.0, 1000.0));
		let pass = crest.height_at(Vec2::new(0.0, 2000.0));
		assert!(summit - pass > 200.0);
		let near_axis = crest.height_at(Vec2::new(10.0, 1000.0));
		assert!(
			summit - near_axis > 5.0,
			"summit should read as a ridge rather than a rounded dome"
		);
		assert_eq!(crest.height_at(Vec2::new(701.0, 1000.0)), 0.0);
		assert!(crest.height_at(Vec2::new(699.0, 1000.0)) < 0.001);
		assert_eq!(crest.height_at(Vec2::new(0.0, -100.0)), 0.0);
	}
}
