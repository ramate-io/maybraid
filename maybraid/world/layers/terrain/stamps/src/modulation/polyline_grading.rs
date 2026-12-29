//! Softmask grading along a piecewise polyline grade.

use crate::region::{
	closest_on_polyline, grade_along_polyline, grade_at_segment, ClosestOnPolyline, Region2D,
	RegionNoise,
};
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

/// Profile on one side of a graded path, measured outwards from its axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradingShoulder {
	/// Distance to the start of the outer slope, in metres.
	pub width: f32,
	/// Rise per horizontal metre beyond the floor.
	pub slope: f32,
	/// Fraction of the grade's retained relief to keep on this side.
	pub relief_scale: f32,
}

impl GradingShoulder {
	fn bounded(self, maximum: f32) -> Self {
		Self {
			width: self.width.clamp(0.0, maximum),
			slope: self.slope.clamp(0.0, MAX_CROSS_SLOPE),
			relief_scale: self.relief_scale.clamp(0.0, 1.0),
		}
	}

	fn lerp(self, other: Self, t: f32) -> Self {
		Self {
			width: self.width + (other.width - self.width) * t,
			slope: self.slope + (other.slope - self.slope) * t,
			relief_scale: self.relief_scale + (other.relief_scale - self.relief_scale) * t,
		}
	}
}

/// Looking along the path, left is the positive perpendicular in XZ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolylineCrossSection {
	pub left: GradingShoulder,
	pub right: GradingShoulder,
}

impl PolylineCrossSection {
	pub fn symmetric(width: f32, slope: f32) -> Self {
		let shoulder = GradingShoulder { width, slope, relief_scale: 1.0 };
		Self { left: shoulder, right: shoulder }
	}

	fn sample(self, next: Self, t: f32, lateral: f32, distance: f32) -> GradingShoulder {
		let along = Smoothstep01::eval(t);
		let left = self.left.lerp(next.left, along);
		let right = self.right.lerp(next.right, along);
		// Blend across the shared floor so relief cannot step at the axis.
		// Around a round end cap the same blend follows the radial angle.
		let radius = distance.max(left.width.min(right.width)).max(f32::EPSILON);
		let across = Smoothstep01::eval(0.5 + 0.5 * lateral / radius);
		right.lerp(left, across)
	}
}

const MAX_CROSS_SLOPE: f32 = 2.0;
const MIN_TRANSITION: f32 = 0.001;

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
	/// Broad patches shared by the floor and both shoulders.
	roughness: Option<RegionNoise>,
	/// Height variation confined to the interior of the surveyed floor.
	floor_relief: Option<RegionNoise>,
	/// Lateral displacement in metres and the protected floor half-width.
	wall_noise: Option<(RegionNoise, f32)>,
	/// Optional local inner widths and bank slopes, aligned with the grade path.
	pub cross_sections: Option<Vec<PolylineCrossSection>>,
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
			outer_radius: outer_radius.max(inner_radius + MIN_TRANSITION),
			mode: PolylineGradeMode::Blend,
			height_noise: None,
			height_noise_add_only: false,
			reference_levels: None,
			retained_relief: 0.0,
			relief_limits: Vec2::ZERO,
			wet_depth_gate: None,
			cross_slope: 0.0,
			roughness: None,
			floor_relief: None,
			wall_noise: None,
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

	/// Blend from smooth slopes to broken rock and pocked floors. The field
	/// is spatial, so adding a survey station cannot restart the pattern.
	pub fn with_roughness(mut self, noise: RegionNoise) -> Self {
		self.roughness = Some(noise);
		self
	}

	/// Local blend from long, smooth slopes (0) to pocked terrain (1).
	pub fn roughness_at(&self, p: Vec2) -> f32 {
		self.roughness
			.as_ref()
			.map_or(1.0, |noise| Smoothstep01::eval(0.5 + noise.sample_height(p)))
	}

	/// Leave low rolls of ground above the support profile inside the floor.
	pub fn with_floor_relief(mut self, noise: RegionNoise) -> Self {
		self.floor_relief = Some(noise);
		self
	}

	/// Vary exposed walls without disturbing the inner floodplain or extending support.
	pub fn with_wall_noise(mut self, noise: RegionNoise, protected_width: f32) -> Self {
		self.wall_noise = Some((noise, protected_width.max(0.0)));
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
		self.wet_depth_gate = Some(Vec2::new(surface, transition_depth.max(MIN_TRANSITION)));
		self
	}

	pub fn with_cross_slope(mut self, slope: f32) -> Self {
		self.cross_slope = slope.clamp(0.0, MAX_CROSS_SLOPE);
		self
	}

	/// Vary both shoulders independently inside the published maximum width.
	pub fn with_cross_sections(
		mut self,
		maximum_half_width: f32,
		sections: &[PolylineCrossSection],
	) -> Self {
		if sections.len() == self.path.len() && !sections.is_empty() {
			self.maximum_half_width = maximum_half_width.max(0.0);
			self.cross_section_matches_region = matches!(&self.region,
				Region2D::Polyline(region) if region.half_width == self.maximum_half_width && region.points == self.path);
			self.cross_sections = Some(
				sections
					.iter()
					.map(|section| PolylineCrossSection {
						left: section.left.bounded(self.maximum_half_width),
						right: section.right.bounded(self.maximum_half_width),
					})
					.collect(),
			);
		}
		self
	}

	fn nearest_station(&self, p: Vec2) -> Option<ClosestOnPolyline> {
		self.cross_sections.as_ref().map(|_| closest_on_polyline(&self.path, p))
	}

	/// Near the inside of a bend, the closest segment can change abruptly.
	/// Average the projected station and lateral offset of nearby segments,
	/// keeping the exact minimum distance for the outer support. The blend
	/// radius vanishes at the axis so the authored center grade stays exact.
	fn projection(&self, p: Vec2, closest: ClosestOnPolyline) -> (usize, f32, f32) {
		let i = closest.segment_index;
		let blend = self.node_blend.min(closest.distance);
		if blend <= f32::EPSILON || self.path.len() == 2 {
			let tangent = (self.path[i + 1] - self.path[i]).normalize_or_zero();
			return (i, closest.local_t, tangent.perp_dot(p - closest.point));
		}
		let mut total = 0.0;
		let mut station = 0.0;
		let mut lateral = 0.0;
		let limit = closest.distance + blend;
		for (j, pair) in self.path.windows(2).enumerate() {
			let delta = pair[1] - pair[0];
			let len = delta.length();
			if len <= f32::EPSILON {
				continue;
			}
			let t = ((p - pair[0]).dot(delta) / (len * len)).clamp(0.0, 1.0);
			let offset = p - (pair[0] + delta * t);
			if offset.length_squared() >= limit * limit {
				continue;
			}
			let weight = Smoothstep01::eval((limit - offset.length()) / blend);
			station += weight * (j as f32 + t);
			lateral += weight * delta.perp_dot(offset) / len;
			total += weight;
		}
		if total == 0.0 {
			return (i, closest.local_t, 0.0);
		}
		let station = station / total;
		let segment = (station as usize).min(self.path.len() - 2);
		(segment, (station - segment as f32).clamp(0.0, 1.0), lateral / total)
	}

	/// Distance outside the local floor, before the shoulder fades into the terrain.
	pub fn floor_distance(&self, p: Vec2) -> f32 {
		self.cross_section_at(p, self.nearest_station(p)).0
	}

	fn cross_section_at(
		&self,
		p: Vec2,
		nearest: Option<ClosestOnPolyline>,
	) -> (f32, GradingShoulder, Option<(usize, f32)>) {
		let mut section = GradingShoulder {
			width: self.maximum_half_width,
			slope: self.cross_slope,
			relief_scale: 1.0,
		};
		let mut station = None;
		if let (Some(profile), Some(closest)) = (&self.cross_sections, nearest) {
			if profile.len() == 1 {
				section = profile[0].left.lerp(profile[0].right, 0.5);
			} else {
				let (i, t, lateral) = self.projection(p, closest);
				section = profile[i].sample(profile[i + 1], t, lateral, closest.distance);
				station = Some((i, t));
				if self.cross_section_matches_region {
					let noise = self.noise.as_ref().map_or(0.0, |n| n.sample_boundary(p));
					return (closest.distance - section.width + noise, section, station);
				}
			}
		}
		let distance = self.region.sdf_with_noise(p, self.noise.as_ref())
			+ (self.maximum_half_width - section.width);
		(distance, section, station)
	}

	pub fn depression_only(mut self) -> Self {
		self.mode = PolylineGradeMode::DepressionOnly;
		self
	}

	pub fn raise_only(mut self) -> Self {
		self.mode = PolylineGradeMode::RaiseOnly;
		self
	}

	fn profile_at(&self, p: Vec2, levels: &[f32], station: Option<(usize, f32)>) -> f32 {
		if let Some((i, t)) = station {
			if levels.len() == self.path.len() {
				return grade_at_segment(&self.path, levels, i, t, self.node_blend);
			}
		}
		grade_along_polyline(&self.path, levels, p, self.node_blend)
	}

	fn target_at(&self, p: Vec2, station: Option<(usize, f32)>) -> f32 {
		let mut graded = self.profile_at(p, &self.levels, station);
		if let Some(hn) = &self.height_noise {
			let s = hn.sample_height(p);
			graded += if self.height_noise_add_only { s.abs() } else { s };
		}
		graded
	}

	// Both end members leave the surveyed low surface intact. The smooth
	// member follows broad rolls. The rough member has a higher shelf with
	// short, rounded hollows cut into it on an independent noise slice.
	fn floor_height(noise: &RegionNoise, p: Vec2, inset: f32, roughness: f32) -> f32 {
		const TOE_FADE_M: f32 = 48.0;
		const SMOOTH_SHARE: f32 = 0.32;
		const SHELF_SHARE: f32 = 0.14;
		const POCKET_FREQUENCY_RATIO: f32 = 4.5;
		const POCKET_ONSET: f32 = 0.05;
		const POCKET_FULL: f32 = 0.52;
		const POCKET_DEPTH_SHARE: f32 = 0.87;
		let params = noise.noise.params();
		let amplitude = params.amplitude;
		if amplitude <= 0.0 {
			return 0.0;
		}
		let unit = (0.5 + 0.5 * noise.sample_height(p) / amplitude).clamp(0.0, 1.0);
		let broad = unit * unit;
		let smooth = SMOOTH_SHARE * broad;
		let fade = Smoothstep01::eval(inset / TOE_FADE_M);
		if roughness <= 0.0 {
			return fade * amplitude * smooth;
		}
		let q = p * (params.frequency * POCKET_FREQUENCY_RATIO);
		let pocket = noise.noise.raw_3d(q.x, q.y, 0.5);
		let hollow = Smoothstep01::eval((pocket - POCKET_ONSET) / (POCKET_FULL - POCKET_ONSET));
		let shelf = SHELF_SHARE + (1.0 - SHELF_SHARE) * broad;
		let rough = shelf * (1.0 - POCKET_DEPTH_SHARE * hollow);
		fade * amplitude * (smooth + (rough - smooth) * roughness)
	}

	/// Graded surface elevation at `(x, z)`.
	pub fn grade_at(&self, x: f32, z: f32) -> f32 {
		let p = Vec2::new(x, z);
		let station = self
			.nearest_station(p)
			.and_then(|nearest| self.cross_section_at(p, Some(nearest)).2);
		self.target_at(p, station)
	}

	pub fn modify_elevation(&self, elevation: f32, x: f32, z: f32) -> f32 {
		let p = Vec2::new(x, z);
		let nearest = self.nearest_station(p);
		let outer = self.outer_radius.max(self.inner_radius + MIN_TRANSITION);
		// Far corners of the reach AABB need only one path walk. A displaced
		// boundary must still be sampled before rejecting a point.
		if self.cross_section_matches_region
			&& self.noise.is_none()
			&& nearest.is_some_and(|c| c.distance >= self.maximum_half_width + outer)
		{
			return elevation;
		}
		let (distance, section, station) = self.cross_section_at(p, nearest);
		if distance >= outer {
			return elevation;
		}
		let weight =
			Smoothstep01::eval((distance + self.inner_radius) / (self.inner_radius + outer));
		let mut graded = self.target_at(p, station);
		if let Some(reference) = &self.reference_levels {
			let datum = self.profile_at(p, reference, station);
			let retained = self.retained_relief * section.relief_scale;
			graded +=
				((elevation - datum) * retained).clamp(self.relief_limits.x, self.relief_limits.y);
		}
		if let Some(noise) = &self.floor_relief {
			if distance < 0.0 {
				graded += Self::floor_height(noise, p, -distance, self.roughness_at(p));
			}
		}
		if section.slope > 0.0 {
			// A rising shoulder stops cutting when it reaches the native surface.
			let mut run = distance;
			if let Some((noise, protected)) = &self.wall_noise {
				let scale = noise.noise.params().amplitude.abs();
				// Start varying broad shoulders before their nominal toe. Where
				// rock already touches water, keep that contact fixed and vary
				// only the face above it. The original outer fade still applies.
				let apron = (section.width - protected).clamp(0.0, scale);
				if run > -apron && graded + (run - scale).max(0.0) * section.slope < elevation {
					let gain = Smoothstep01::eval((run + apron) / scale.max(MIN_TRANSITION));
					let warp = noise.sample_height(p).clamp(-scale, scale);
					// Quiet slopes fill concavities without cutting into the support
					// used by tributaries. Round off the transition at zero warp.
					const ROUNDING_SHARE: f32 = 0.1;
					let rounding = scale * ROUNDING_SHARE;
					let fill = 0.5 * ((warp * warp + rounding * rounding).sqrt() - warp);
					run += (warp + fill * (1.0 - self.roughness_at(p))) * gain;
				}
			}
			graded = (graded + run.max(0.0) * section.slope).min(elevation);
		}
		let mut toward = weight * elevation + (1.0 - weight) * graded;
		if let Some(gate) = self.wet_depth_gate {
			toward = elevation
				+ (toward - elevation) * Smoothstep01::eval((gate.x - elevation) / gate.y);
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
	fn rough_floors_have_short_hollows_and_smooth_floors_keep_long_slopes() {
		let noise = RegionNoise::from_seed(15, 1.0 / 330.0, 16.0);
		let profile = |x, roughness| {
			RegionPolylineGradingModulation::floor_height(
				&noise,
				Vec2::new(x, 84.0),
				80.0,
				roughness,
			)
		};
		let mut bends = [0.0; 2];
		let mut hollows = 0;
		for i in 1..500 {
			let x = i as f32 * 8.0;
			for (j, roughness) in [0.0, 1.0].into_iter().enumerate() {
				let height = profile(x, roughness);
				assert!((0.0..=16.0).contains(&height));
				let left = profile(x - 24.0, roughness);
				let right = profile(x + 24.0, roughness);
				bends[j] += (height - 0.5 * (left + right)).abs();
				hollows += usize::from(j == 1 && height + 1.0 < left.min(right));
			}
		}
		assert!(hollows > 0 && bends[1] > 3.0 * bends[0]);
	}

	#[test]
	fn floor_relief_preserves_support_and_stops_at_the_wall() {
		let path = vec![Vec2::ZERO, Vec2::X * 2000.0];
		let plain = RegionPolylineGradingModulation::new(
			Region2D::Polyline(PolylineRegion::new(path.clone(), 150.0)),
			path,
			vec![107.0; 2],
			0.0,
			400.0,
		)
		.with_cross_slope(1.0)
		.with_retained_relief(vec![500.0; 2], 0.5, Vec2::new(-6.0, 12.0))
		.depression_only();
		let rolling = plain.clone().with_floor_relief(RegionNoise::from_seed(7, 0.01, 18.0));
		let mut low = f32::MAX;
		let mut high = f32::MIN;
		for i in 1..200 {
			let x = i as f32 * 10.0;
			// Retaining -6 m leaves only one metre above the water.
			let bed = rolling.modify_elevation(400.0, x, 70.0);
			assert!(bed >= plain.modify_elevation(400.0, x, 70.0));
			low = low.min(bed);
			high = high.max(bed);
			assert_eq!(rolling.grade_at(x, 70.0), plain.grade_at(x, 70.0));
			assert_eq!(rolling.modify_elevation(90.0, x, 70.0), 90.0);
			for y in [150.0, 170.0, 600.0] {
				assert_eq!(
					rolling.modify_elevation(400.0, x, y),
					plain.modify_elevation(400.0, x, y)
				);
			}
		}
		assert!(high - low > 3.0 && high <= 119.0, "range {low}..{high}");
	}

	#[test]
	fn wall_relief_preserves_the_floor_toe_and_outer_support() {
		let path = vec![Vec2::ZERO, Vec2::X * 2000.0];
		let plain = RegionPolylineGradingModulation::new(
			Region2D::Polyline(PolylineRegion::new(path.clone(), 100.0)),
			path,
			vec![0.0, 0.0],
			0.0,
			500.0,
		)
		.with_cross_slope(1.0)
		.depression_only();
		let rough = plain.clone().with_wall_noise(RegionNoise::from_seed(5, 0.01, 80.0), 100.0);
		let varied = rough.clone().with_roughness(RegionNoise::from_seed(42, 0.002, 1.0));
		let mut relief = 0.0_f32;
		let mut filled = 0.0_f32;
		for i in 1..100 {
			let x = i as f32 * 17.0;
			for y in [0.0, 99.0, 100.0, 600.0, 650.0] {
				assert_eq!(
					plain.modify_elevation(500.0, x, y),
					rough.modify_elevation(500.0, x, y)
				);
			}
			let wall = rough.modify_elevation(500.0, x, 200.0);
			assert!((0.0..500.0).contains(&wall));
			let slope = varied.modify_elevation(500.0, x, 200.0);
			assert!(slope >= wall, "smoothing undercut the hydraulic support at {x}");
			filled = filled.max(slope - wall);
			relief = relief.max((wall - plain.modify_elevation(500.0, x, 200.0)).abs());
		}
		assert!(relief > 10.0 && filled > 1.0);
	}

	#[test]
	fn asymmetric_grades_join_across_axis_end_caps_and_inside_bends() {
		let path = vec![Vec2::ZERO, Vec2::new(1000.0, 0.0), Vec2::new(1000.0, 1000.0)];
		let wide = GradingShoulder { width: 500.0, slope: 0.2, relief_scale: 0.2 };
		let narrow = GradingShoulder { width: 100.0, slope: 1.4, relief_scale: 1.0 };
		let section = PolylineCrossSection { left: wide, right: narrow };
		let grade = RegionPolylineGradingModulation::new(
			Region2D::Polyline(PolylineRegion::new(path.clone(), 500.0)),
			path,
			vec![200.0, 150.0, 100.0],
			0.0,
			300.0,
		)
		.with_cross_sections(
			500.0,
			&[section, section, PolylineCrossSection { left: narrow, right: wide }],
		)
		.with_retained_relief(vec![300.0; 3], 0.5, Vec2::new(-8.0, 24.0))
		.with_node_blend(120.0)
		.depression_only();
		assert_eq!(grade.grade_at(500.0, 0.0), 175.0);
		for p in [Vec2::new(500.0, 0.0), Vec2::new(-300.0, 0.0), Vec2::new(650.0, 350.0)] {
			let a = grade.modify_elevation(320.0, p.x, p.y - 0.01);
			let b = grade.modify_elevation(320.0, p.x, p.y + 0.01);
			assert!((a - b).abs() < 0.1, "step at {p:?}: {a} versus {b}");
		}
	}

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
		.with_cross_sections(
			600.0,
			&[
				PolylineCrossSection::symmetric(100.0, 1.45),
				PolylineCrossSection::symmetric(300.0, 0.7),
				PolylineCrossSection::symmetric(600.0, 0.12),
			],
		)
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
		let narrow =
			grade.with_cross_sections(600.0, &[PolylineCrossSection::symmetric(100.0, 0.0); 3]);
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
