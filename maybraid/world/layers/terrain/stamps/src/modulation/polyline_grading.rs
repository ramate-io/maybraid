//! Softmask grading along a piecewise polyline grade.

use crate::region::{closest_on_polyline, grade_along_polyline, Region2D, RegionNoise};
use bevy_math::Vec2;
use procedural_common::Smoothstep01;

/// How graded elevation blends with the incoming heightfield.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolylineGradeMode {
	/// Softmask lerp toward the grade.
	Blend,
	/// Never raise above the incoming elevation (channel floor).
	DepressionOnly,
	/// Never lower below the incoming elevation (bank / skirt lift).
	RaiseOnly,
}

/// Blend toward a surface graded along polyline node elevations.
///
/// Between nodes, elevation lerps along the owning segment. Near vertices,
/// inbound/outbound pitches are blended ([`grade_along_polyline`]).
#[derive(Debug, Clone)]
pub struct RegionPolylineGradingModulation {
	pub region: Region2D,
	pub path: Vec<Vec2>,
	/// Per-vertex elevations (`len` should match [`Self::path`]).
	pub levels: Vec<f32>,
	/// Path-distance blend radius for inbound/outbound pitch mixing at nodes.
	pub node_blend: f32,
	pub noise: Option<RegionNoise>,
	pub inner_radius: f32,
	pub outer_radius: f32,
	pub mode: PolylineGradeMode,
	/// Optional additive height noise on the graded target.
	pub height_noise: Option<RegionNoise>,
	/// When true, height noise only raises above the grade (`|sample|`).
	pub height_noise_add_only: bool,
	/// Optional coarse datum sampled before local detail was added. Retain the
	/// incoming departure from this datum, rather than flattening every scale.
	pub reference_levels: Option<Vec<f32>>,
	pub retained_relief: f32,
	pub relief_limits: Vec2,
	/// Optional water level and depth interval: preserve dry terrain exactly.
	pub wet_depth_gate: Option<Vec2>,
	/// Optional rising bank target outside the inner footprint (metres/metre).
	pub cross_slope: f32,
	/// Optional local inner widths and bank slopes, aligned with the grade path.
	pub cross_sections: Option<Vec<Vec2>>,
	/// Conservative footprint radius used to publish the enclosing support.
	pub maximum_half_width: f32,
	/// Established once while constructing this immutable grading recipe.
	cross_section_matches_region: bool,
}

impl RegionPolylineGradingModulation {
	pub fn new(
		region: Region2D,
		path: Vec<Vec2>,
		levels: Vec<f32>,
		inner_radius: f32,
		outer_radius: f32,
	) -> Self {
		Self {
			region,
			path,
			levels,
			node_blend: 0.0,
			noise: None,
			inner_radius,
			outer_radius: outer_radius.max(inner_radius + 0.001),
			mode: PolylineGradeMode::Blend,
			height_noise: None,
			height_noise_add_only: false,
			reference_levels: None,
			retained_relief: 0.0,
			relief_limits: Vec2::ZERO,
			wet_depth_gate: None,
			cross_slope: 0.0,
			cross_sections: None,
			maximum_half_width: 0.0,
			cross_section_matches_region: false,
		}
	}

	/// Convenience: two-endpoint grade sampled along the whole path length.
	pub fn from_head_toe(
		region: Region2D,
		path: Vec<Vec2>,
		head_elevation: f32,
		toe_elevation: f32,
		inner_radius: f32,
		outer_radius: f32,
	) -> Self {
		let n = path.len().max(1);
		let mut levels = Vec::with_capacity(n);
		if n == 1 {
			levels.push(head_elevation);
		} else {
			for i in 0..n {
				let t = i as f32 / (n - 1) as f32;
				levels.push(head_elevation + (toe_elevation - head_elevation) * t);
			}
		}
		Self::new(region, path, levels, inner_radius, outer_radius)
	}

	pub fn with_node_blend(mut self, node_blend: f32) -> Self {
		self.node_blend = node_blend.max(0.0);
		self
	}

	pub fn with_noise(mut self, noise: RegionNoise) -> Self {
		self.noise = Some(noise);
		self
	}

	pub fn with_height_noise(mut self, noise: RegionNoise) -> Self {
		self.height_noise = Some(noise);
		self.height_noise_add_only = false;
		self
	}

	/// Height noise that only raises above the grade (never lowers).
	pub fn with_height_noise_add_only(mut self, noise: RegionNoise) -> Self {
		self.height_noise = Some(noise);
		self.height_noise_add_only = true;
		self
	}

	pub fn with_retained_relief(
		mut self,
		reference_levels: Vec<f32>,
		fraction: f32,
		limits: Vec2,
	) -> Self {
		self.reference_levels = Some(reference_levels);
		self.retained_relief = fraction.clamp(0.0, 1.0);
		self.relief_limits = Vec2::new(limits.x.min(limits.y), limits.x.max(limits.y));
		self
	}

	pub fn below_water_only(mut self, surface: f32, transition_depth: f32) -> Self {
		self.wet_depth_gate = Some(Vec2::new(surface, transition_depth.max(0.001)));
		self
	}

	pub fn with_cross_slope(mut self, slope: f32) -> Self {
		self.cross_slope = slope.clamp(0.0, 2.0);
		self
	}

	/// Vary the inner floor and rising shoulders without enlarging the published
	/// maximum-radius region. Empty profiles preserve the constant-width recipe.
	pub fn with_cross_sections(
		mut self,
		maximum_half_width: f32,
		widths: &[f32],
		slopes: &[f32],
	) -> Self {
		if widths.len() == self.path.len() && slopes.len() == self.path.len() && !widths.is_empty()
		{
			self.maximum_half_width = maximum_half_width.max(0.0);
			self.cross_section_matches_region = matches!(&self.region,
				Region2D::Polyline(region) if region.half_width == self.maximum_half_width && region.points == self.path);
			self.cross_sections = Some(
				widths
					.iter()
					.zip(slopes)
					.map(|(&w, &s)| {
						Vec2::new(w.clamp(0.0, self.maximum_half_width), s.clamp(0.0, 2.0))
					})
					.collect(),
			);
		}
		self
	}

	fn cross_section_at(&self, p: Vec2) -> (Vec2, Option<f32>) {
		let Some(profile) = &self.cross_sections else {
			return (Vec2::new(self.maximum_half_width, self.cross_slope), None);
		};
		if profile.len() == 1 {
			return (profile[0], None);
		}
		let closest = closest_on_polyline(&self.path, p);
		let i = closest.segment_index.min(profile.len() - 2);
		let t = Smoothstep01::eval(closest.local_t);
		(
			profile[i].lerp(profile[i + 1], t),
			(self.cross_section_matches_region && self.noise.is_none()).then_some(closest.distance),
		)
	}

	pub fn depression_only(mut self) -> Self {
		self.mode = PolylineGradeMode::DepressionOnly;
		self
	}

	pub fn raise_only(mut self) -> Self {
		self.mode = PolylineGradeMode::RaiseOnly;
		self
	}

	/// Graded surface elevation at `(x, z)`.
	pub fn grade_at(&self, x: f32, z: f32) -> f32 {
		let mut graded =
			grade_along_polyline(&self.path, &self.levels, Vec2::new(x, z), self.node_blend);
		if let Some(hn) = &self.height_noise {
			let s = hn.sample_height(Vec2::new(x, z));
			graded += if self.height_noise_add_only { s.abs() } else { s };
		}
		graded
	}

	pub fn modify_elevation(&self, elevation: f32, x: f32, z: f32) -> f32 {
		let p = Vec2::new(x, z);
		let (section, path_distance) = self.cross_section_at(p);
		let (weight, rise) = if self.cross_slope > 0.0 || self.cross_sections.is_some() {
			// Reuse this one footprint-distance evaluation for both the fade and
			// bank profile. No extra path walk is needed for rising shoulders.
			let distance = path_distance.map(|d| d - section.x).unwrap_or_else(|| {
				self.region.sdf_with_noise(p, self.noise.as_ref())
					+ (self.maximum_half_width - section.x).max(0.0)
			});
			let outer = self.outer_radius.max(self.inner_radius + 0.001);
			let weight = if distance < -self.inner_radius {
				0.0
			} else if distance > outer {
				1.0
			} else {
				Smoothstep01::eval((distance + self.inner_radius) / (self.inner_radius + outer))
			};
			(weight, distance.max(0.0) * section.y)
		} else {
			(
				self.region.softmask_weight(
					p,
					self.inner_radius,
					self.outer_radius,
					self.noise.as_ref(),
				),
				0.0,
			)
		};
		if weight >= 1.0 {
			return elevation;
		}
		let mut graded = self.grade_at(x, z);
		if let Some(reference) = &self.reference_levels {
			let datum = grade_along_polyline(&self.path, reference, p, self.node_blend);
			graded += ((elevation - datum) * self.retained_relief)
				.clamp(self.relief_limits.x, self.relief_limits.y);
		}
		if section.y > 0.0 {
			// This optional bank profile only lowers terrain. A rising target
			// reaches incoming high ground and stops cutting; it never builds a wall.
			graded = (graded + rise).min(elevation);
		}
		let mut toward = weight * elevation + (1.0 - weight) * graded;
		if let Some(gate) = self.wet_depth_gate {
			let t = ((gate.x - elevation) / gate.y).clamp(0.0, 1.0);
			toward = elevation + (toward - elevation) * t * t * (3.0 - 2.0 * t);
		}
		match self.mode {
			PolylineGradeMode::Blend => toward,
			PolylineGradeMode::DepressionOnly => toward.min(elevation),
			PolylineGradeMode::RaiseOnly => toward.max(elevation),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::region::PolylineRegion;

	#[test]
	fn varying_floodplain_preserves_confined_ridges_and_smooth_support() {
		let path = vec![Vec2::ZERO, Vec2::new(0.0, 2000.0), Vec2::new(0.0, 4000.0)];
		let grade = RegionPolylineGradingModulation::new(
			Region2D::Polyline(PolylineRegion::new(path.clone(), 600.0)),
			path,
			vec![100.0; 3],
			0.0,
			300.0,
		)
		.with_cross_sections(600.0, &[100.0, 300.0, 600.0], &[1.45, 0.7, 0.12])
		.depression_only();
		assert_eq!(
			grade.modify_elevation(300.0, 300.0, 0.0),
			300.0,
			"confined shoulder must retain its high ridge"
		);
		assert_eq!(
			grade.modify_elevation(300.0, 400.0, 4000.0),
			100.0,
			"a distant confined section must not pinch the broad floodplain"
		);
		assert_eq!(grade.modify_elevation(300.0, 901.0, 2000.0), 300.0);
		let a = grade.modify_elevation(300.0, 500.0, 1999.9);
		let b = grade.modify_elevation(300.0, 500.0, 2000.0);
		let c = grade.modify_elevation(300.0, 500.0, 2000.1);
		assert!(
			(c - a).abs() < 0.001 && (c - 2.0 * b + a).abs() < 0.001,
			"width and shoulder slope must join smoothly at a profile station"
		);
		let narrow = grade.with_cross_sections(600.0, &[100.0; 3], &[0.0; 3]);
		assert_eq!(
			narrow.modify_elevation(300.0, 450.0, 2000.0),
			300.0,
			"local support must shrink even when every width is below the published maximum"
		);
	}

	#[test]
	fn grade_follows_piecewise_nodes() -> anyhow::Result<()> {
		let path = vec![Vec2::new(0.0, 0.0), Vec2::new(50.0, 0.0), Vec2::new(100.0, 0.0)];
		let levels = vec![50.0, 40.0, 40.0];
		let region = Region2D::Polyline(PolylineRegion::new(path.clone(), 8.0));
		let g = RegionPolylineGradingModulation::new(region, path, levels, 0.0, 2.0);
		assert!((g.grade_at(25.0, 0.0) - 45.0).abs() < 1e-3);
		assert!((g.grade_at(75.0, 0.0) - 40.0).abs() < 1e-3);
		Ok(())
	}

	#[test]
	fn depression_only_never_raises() -> anyhow::Result<()> {
		let path = vec![Vec2::new(0.0, 0.0), Vec2::new(20.0, 0.0)];
		let levels = vec![50.0, 40.0];
		let region = Region2D::Polyline(PolylineRegion::new(path.clone(), 6.0));
		let g =
			RegionPolylineGradingModulation::new(region, path, levels, 0.0, 2.0).depression_only();
		assert_eq!(g.modify_elevation(30.0, 10.0, 0.0), 30.0);
		assert!(g.modify_elevation(80.0, 10.0, 0.0) < 80.0);
		Ok(())
	}

	#[test]
	fn add_only_height_noise_never_lowers_grade() -> anyhow::Result<()> {
		let path = vec![Vec2::new(0.0, 0.0), Vec2::new(40.0, 0.0)];
		let levels = vec![20.0, 20.0];
		let region = Region2D::Polyline(PolylineRegion::new(path.clone(), 8.0));
		let noise = RegionNoise::from_seed(1, 0.05, 4.0);
		let bipolar = RegionPolylineGradingModulation::new(
			region.clone(),
			path.clone(),
			levels.clone(),
			0.0,
			2.0,
		)
		.with_height_noise(noise.clone());
		let add_only = RegionPolylineGradingModulation::new(region, path, levels, 0.0, 2.0)
			.with_height_noise_add_only(noise);
		let x = 20.0;
		let z = 0.0;
		let base = 20.0;
		assert!(add_only.grade_at(x, z) >= base - 1.0e-4);
		assert!(
			(add_only.grade_at(x, z) - base - (bipolar.grade_at(x, z) - base).abs()).abs() < 1.0e-4
		);
		Ok(())
	}
}
