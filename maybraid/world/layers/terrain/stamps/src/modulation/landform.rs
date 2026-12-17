//! Compact, overlapping regional shoulders without additive overlap spikes.

use crate::region::RegionNoise;
use bevy_math::Vec2;
use procedural_common::Smoothstep01;
use std::ops::Range;
use std::sync::Arc;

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
		self.contour_weight(p, 0.0)
	}

	fn contour_weight(&self, p: Vec2, offset: f32) -> f32 {
		let d = p - self.center;
		let local = Vec2::new(d.dot(self.axis), d.dot(Vec2::new(-self.axis.y, self.axis.x)));
		let radius = (local / self.radii.max(Vec2::splat(1.0))).length();
		if radius >= 1.0 {
			return 0.0;
		}
		// Shift the shoulder within its published support. Both endpoints
		// stay fixed, and the radial map is monotone for |offset| <= 1.
		let radius = radius + offset * radius * (1.0 - radius);
		let core = self.core.clamp(0.0, 0.8);
		let t = ((radius - core) / (1.0 - core)).clamp(0.0, 1.0);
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

/// A band of resistant rock intersected by a lake. Only an actual
/// crossing from dry terrain to a submerged floor exposes a face.
#[derive(Debug, Clone)]
pub struct LakeShore {
	pub water: f32,
	pub exposure: RegionNoise,
	/// Independent sediment patches shared across the whole basin contour.
	pub sediment: RegionNoise,
}

impl LakeShore {
	fn profile(&self, p: Vec2, native: f32, floor: f32, graded: f32) -> f32 {
		const MAX_RISE_M: f32 = 160.0;
		const ROCK_RELIEF_M: f32 = 80.0;
		const MIN_DEPTH_M: f32 = 20.0;
		const EXPOSURE_START: f32 = 0.08;
		const FULL_EXPOSURE: f32 = 0.46;
		const TOE_FRACTION: f32 = 0.04;
		const RISE_SHARE: f32 = 0.48;

		let head = native - self.water;
		let depth = self.water - floor;
		let h = graded - self.water;
		if head <= 0.0 || depth <= 0.0 || h.abs() >= MAX_RISE_M {
			return graded;
		}
		let room = if h >= 0.0 { head } else { depth }.min(MAX_RISE_M);
		let x = h.abs() / room;
		if x >= 1.0 {
			return graded;
		}
		let exposure = Smoothstep01::eval(
			(self.exposure.sample_height(p) - EXPOSURE_START) / (FULL_EXPOSURE - EXPOSURE_START),
		) * Smoothstep01::eval(head / ROCK_RELIEF_M)
			* Smoothstep01::eval(depth / MIN_DEPTH_M);
		// Concentrate existing relief across the waterline, fading back
		// to the original profile at either end. RISE_SHARE < 1/2 keeps
		// this remapping monotone even on a fully exposed face.
		let rock = graded + h * exposure * RISE_SHARE * (1.0 - x).powi(2) / (x + TOE_FRACTION);
		// Grade a beach across the *terrain* contour, including the wet
		// side. Fade into the deep floor and never cut the dry hillside.
		const TOE_DEPTH_M: f32 = 26.0;
		const SHELF_DEPTH_M: f32 = 14.0;
		const CREST_M: f32 = 1.6;
		const RETAINED_SLOPE: f32 = 0.16;
		const PATCH_START: f32 = -0.2;
		const PATCH_FULL: f32 = 0.2;
		const ROCK_CUTOFF: f32 = 0.12;
		let beach = self.water + CREST_M + h * RETAINED_SLOPE;
		if beach <= graded || h <= -TOE_DEPTH_M || exposure >= ROCK_CUTOFF {
			return rock;
		}
		let supply = Smoothstep01::eval(
			(self.sediment.sample_height(p) - PATCH_START) / (PATCH_FULL - PATCH_START),
		);
		let toe = Smoothstep01::eval((h + TOE_DEPTH_M) / (TOE_DEPTH_M - SHELF_DEPTH_M));
		let room = Smoothstep01::eval(head / (2.0 * CREST_M))
			* Smoothstep01::eval((graded - floor) / SHELF_DEPTH_M);
		let shelter = 1.0 - Smoothstep01::eval(exposure / ROCK_CUTOFF);
		rock + supply * toe * room * shelter * (beach.min(native) - graded).max(0.0)
	}
}

/// A resistant bed exposed along part of a regional shoulder. Its contour
/// follows the union of the lobes, so the face never traces their internal seams.
#[derive(Debug, Clone)]
pub struct LandformBluff {
	/// Foot and lip in normalized envelope coverage, from 0 (plain) to 1 (cap).
	pub face: Range<f32>,
	/// Fraction of the existing rise concentrated into a fully exposed face.
	pub rise_fraction: f32,
	/// Offset the contour at headland and outcrop scales.
	pub warp: [RegionNoise; 2],
	/// Below the lower threshold erosion leaves the original gentle grade.
	pub exposure: RegionNoise,
	pub exposure_thresholds: Range<f32>,
}

impl LandformBluff {
	fn coverage(&self, p: Vec2, broad: f32) -> f32 {
		if broad <= 0.0 || broad >= 1.0 {
			return broad;
		}
		let thresholds = &self.exposure_thresholds;
		let exposed = Smoothstep01::eval(
			(self.exposure.sample_height(p) - thresholds.start)
				/ (thresholds.end - thresholds.start).max(f32::EPSILON),
		);
		if exposed == 0.0 {
			return broad;
		}
		let offset = self.warp.iter().map(|n| n.sample_boundary(p)).sum::<f32>();
		let width = (self.face.end - self.face.start).clamp(f32::EPSILON, 1.0);
		let foot = (self.face.start + offset).clamp(0.0, 1.0 - width);
		let cap = Smoothstep01::eval((broad - foot) / width);
		// Blend two bounded profiles. Even a fully exposed cliff cannot
		// overshoot the original summit or dig a trench below the plain.
		broad + (cap - broad) * self.rise_fraction.clamp(0.0, 1.0) * exposed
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
	pub bluff: Option<Arc<LandformBluff>>,
	pub shore: Option<Arc<LakeShore>>,
	/// Shared radial deformation for overlapping lobes, sampled once per column.
	pub contour: Option<Arc<RegionNoise>>,
}

impl LandformEnvelopeModulation {
	pub fn modify_elevation(&self, elevation: f32, x: f32, z: f32) -> f32 {
		let p = Vec2::new(x, z);
		let mut exterior = 1.0;
		let mut total = 0.0;
		let mut target = 0.0;
		let offset = self.contour.as_ref().map_or(0.0, |n| n.sample_boundary(p).clamp(-1.0, 1.0));
		for lobe in &self.lobes {
			let weight = lobe.contour_weight(p, offset);
			if weight <= 0.0 {
				continue;
			}
			exterior *= 1.0 - weight;
			total += weight;
			target += weight * (lobe.level + lobe.tilt.dot(p - lobe.center));
		}
		let broad = if total > 0.0 {
			let union = 1.0 - exterior;
			let coverage = self.bluff.as_ref().map_or(union, |bluff| bluff.coverage(p, union));
			let change = target / total + (self.retained_relief - 1.0) * elevation;
			let graded = elevation + coverage * change;
			self.shore
				.as_ref()
				.map_or(graded, |shore| shore.profile(p, elevation, elevation + change, graded))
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
	fn shore_steepens_both_sides_without_moving_the_waterline() {
		let shore = LakeShore {
			water: -35.0,
			exposure: RegionNoise::from_seed(3, 0.01, 1.0),
			sediment: RegionNoise::from_seed(4, 0.01, 1.0),
		};
		let p = (0..128)
			.map(|i| Vec2::new(i as f32 * 17.0, 25.0))
			.max_by(|&a, &b| {
				shore.exposure.sample_height(a).total_cmp(&shore.exposure.sample_height(b))
			})
			.unwrap();
		let at = |h| shore.profile(p, 125.0, -110.0, h);
		assert_eq!(at(shore.water), shore.water);
		assert_eq!(at(-110.0), -110.0);
		assert_eq!(at(125.0), 125.0);
		assert!(at(-32.0) > -25.0 && at(-38.0) < -45.0);
		let mut prev = at(-110.0);
		for i in 1..=2350 {
			let value = at(-110.0 + i as f32 * 0.1);
			assert!(value >= prev && value <= 125.0);
			prev = value;
		}
		// A dry island interior or an already submerged shelf has no crossing.
		assert_eq!(shore.profile(p, 125.0, -24.0, -20.0), -20.0);
		assert_eq!(shore.profile(p, -40.0, -110.0, -45.0), -45.0);
	}

	#[test]
	fn sheltered_sediment_builds_a_monotone_beach_across_the_old_waterline() {
		let shore = LakeShore {
			water: 0.0,
			exposure: RegionNoise::from_seed(3, 0.01, 0.0),
			sediment: RegionNoise::from_seed(4, 0.01, 1.0),
		};
		let p = (0..128)
			.map(|i| Vec2::new(i as f32 * 17.0, 25.0))
			.max_by(|&a, &b| {
				shore.sediment.sample_height(a).total_cmp(&shore.sediment.sample_height(b))
			})
			.unwrap();
		let at = |h| shore.profile(p, 100.0, -75.0, h);
		assert_eq!(at(-30.0), -30.0);
		assert_eq!(at(10.0), 10.0);
		assert!(at(-5.0) > 0.0);
		assert!((-1.0..0.0).contains(&at(-14.0)));
		let mut last = at(-30.0);
		for i in -299..=100 {
			let h = i as f32 * 0.1;
			let raised = at(h);
			assert!(raised >= h && raised >= last);
			last = raised;
		}
	}

	#[test]
	fn exposed_bed_concentrates_rise_without_overshoot_or_extra_summits() {
		let calm = RegionNoise::from_seed(42, 1.0, 0.0);
		let mut bluff = LandformBluff {
			face: 0.45..0.5,
			rise_fraction: 0.3,
			warp: [calm.clone(), calm.clone()],
			exposure: calm,
			exposure_thresholds: -1.0..0.0,
		};
		let mut last = 0.0;
		for i in 0..=1000 {
			let coverage = bluff.coverage(Vec2::ZERO, i as f32 / 1000.0);
			assert!((last..=1.0).contains(&coverage));
			last = coverage;
		}
		let rise = bluff.coverage(Vec2::ZERO, 0.5) - bluff.coverage(Vec2::ZERO, 0.45);
		assert!(rise > 0.3);
		bluff.exposure_thresholds = 0.0..1.0;
		assert_eq!(bluff.coverage(Vec2::ZERO, 0.45), 0.45);
	}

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
			bluff: None,
			shore: None,
			contour: None,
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
