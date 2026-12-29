//! Explicit, bounded waterfall sites derived from the final solved profile.
//!
//! This pass neither edits hydraulic levels nor invents a drop on a smooth
//! reach. A site records an existing concentrated grade break and gives terrain
//! and presentation the same semantic lips, direction and downstream support.

use super::{BasinPlan, BasinPointKey, BasinReach};
use bevy_math::Vec2;
use procedural_common::Bounds2;
use terrain_stamps::{
	PolylineCrossSection, PolylineRegion, Region2D, RegionNoise, RegionPolylineGradingModulation,
	StampModulation,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Waterfall {
	/// Stable semantic identity from the parent reach and the two solved lips.
	pub key: u64,
	/// Both lips belong to this unsplit directed reach.
	pub reach_key: u64,
	pub from: BasinPointKey,
	pub to: BasinPointKey,
	pub upstream_lip: Vec2,
	pub downstream_lip: Vec2,
	pub upstream_level: f32,
	pub downstream_level: f32,
	pub half_width: f32,
	pub depth: f32,
	/// Length of the lower apron beyond the downstream lip.
	pub runout: f32,
	pub falloff: f32,
}

impl Waterfall {
	pub fn axis(&self) -> Vec2 {
		(self.downstream_lip - self.upstream_lip).normalize_or_zero()
	}

	pub fn drop_height(&self) -> f32 {
		(self.upstream_level - self.downstream_level).max(0.0)
	}

	fn boundary_noise(&self) -> f32 {
		(self.half_width * 0.04).min(3.0)
	}

	/// Includes the full fan, rounded endpoint caps, fade and boundary wobble.
	pub fn bounds(&self) -> Bounds2 {
		let end = self.downstream_lip + self.axis() * self.runout;
		let pad = Vec2::splat(self.half_width * 1.25 + self.falloff + self.boundary_noise() * 2.0);
		Bounds2 { min: self.upstream_lip.min(end) - pad, max: self.upstream_lip.max(end) + pad }
	}

	/// Narrow depression following the existing sharp solved drop, then a short
	/// lower apron. Zero node blend avoids smearing the brink into a broad ramp.
	/// Widths fan downstream; the published AABB hard-bounds every perturbation.
	pub fn stamp(&self) -> StampModulation {
		let path = vec![
			self.upstream_lip,
			self.downstream_lip,
			self.downstream_lip + self.axis() * self.runout,
		];
		let maximum = self.half_width * 1.25;
		let modulation = RegionPolylineGradingModulation::new(
			Region2D::Polyline(PolylineRegion::new(path.clone(), maximum)),
			path,
			vec![
				self.upstream_level - self.depth,
				self.downstream_level - self.depth,
				self.downstream_level - self.depth,
			],
			0.0,
			self.falloff,
		)
		.with_node_blend(0.0)
		.with_cross_sections(
			maximum,
			&[self.half_width, self.half_width * 1.12, maximum]
				.map(|w| PolylineCrossSection::symmetric(w, 1.0)),
		)
		.with_noise(RegionNoise::from_seed(
			self.key as u32,
			1.0 / (self.half_width * 2.0).max(1.0),
			self.boundary_noise(),
		))
		.depression_only();
		StampModulation::PolylineGrading(modulation).bind_to_cell(self.bounds())
	}

	fn overlaps(a: Bounds2, b: Bounds2) -> bool {
		a.min.x <= b.max.x && a.max.x >= b.min.x && a.min.y <= b.max.y && a.max.y >= b.min.y
	}

	fn point_distance_squared(point: Vec2, start: Vec2, end: Vec2) -> f32 {
		let axis = end - start;
		let t = ((point - start).dot(axis) / axis.length_squared().max(1e-8)).clamp(0.0, 1.0);
		point.distance_squared(start + axis * t)
	}

	fn from_run(seed: u32, reach: &BasinReach, start: usize, end: usize) -> Option<Self> {
		let arc: f32 = reach.path[start..=end].windows(2).map(|p| p[0].distance(p[1])).sum();
		let chord = reach.path[start].distance(reach.path[end]);
		let drop = reach.levels[start] - reach.levels[end];
		let width = reach.channel_half_width;
		// Production survey stations can be hundreds of metres apart. Permit a
		// coarse concentrated cascade when adjacent stations establish its scale,
		// while keeping both an absolute and a channel-relative support ceiling.
		let neighbor_spacing = reach.path[start - 1]
			.distance(reach.path[start])
			.max(reach.path[end].distance(reach.path[end + 1]));
		// Narrow creeks can descend a whole valley wall. Require several
		// consecutive steep samples before allowing this longer cascade.
		const MIN_CASCADE_SEGMENTS: usize = 3;
		const CASCADE_SPAN_M: f32 = 160.0;
		// A concentrated drop can occupy one whole support interval even
		// on a narrow tributary. Keep the grade and terrain checks below.
		const SINGLE_DROP_SPAN_M: f32 = super::junctions::SUPPORT_SPACING_M;
		let span_limit =
			if end - start >= MIN_CASCADE_SEGMENTS { CASCADE_SPAN_M } else { SINGLE_DROP_SPAN_M };
		let maximum_span = (width * 3.0)
			.max(neighbor_spacing * 1.25)
			.min(width * 12.0)
			.clamp(span_limit, 800.0);
		if chord < 4.0
			|| chord < arc * 0.95
			|| arc > maximum_span
			|| drop < (width * 0.75).max(24.0)
		{
			return None;
		}
		let before = (reach.levels[start - 1] - reach.levels[start])
			/ reach.path[start - 1].distance(reach.path[start]);
		let after = (reach.levels[end] - reach.levels[end + 1])
			/ reach.path[end].distance(reach.path[end + 1]);
		// A continuous steep rapid remains a rapid: the drop must still be at
		// least twice both neighboring grades, in addition to the 45% run grade.
		if drop / arc < before.max(after).max(0.02) * 2.0 {
			return None;
		}
		let rebound_limit = (drop * 0.2).min(24.0);
		if reach.terrain_reference[start] - reach.terrain_reference[start - 1] > rebound_limit
			|| reach.terrain_reference[end + 1] - reach.terrain_reference[end] > rebound_limit
		{
			return None;
		}
		// Require the native survey to support each part of the solved drop.
		// An incompatible endpoint constraint or isolated upward survey spike
		// must not be reinterpreted as a new landform.
		for i in start..end {
			let native_drop = reach.terrain_reference[i] - reach.terrain_reference[i + 1];
			let solved_drop = reach.levels[i] - reach.levels[i + 1];
			if native_drop < solved_drop * 0.6 || native_drop > solved_drop * 2.5 {
				return None;
			}
		}
		let before_axis = (reach.path[start] - reach.path[start - 1]).normalize_or_zero();
		let after_axis = (reach.path[end + 1] - reach.path[end]).normalize_or_zero();
		let axis = (reach.path[end] - reach.path[start]) / chord;
		if before_axis.dot(axis) < 0.75 || after_axis.dot(axis) < 0.75 {
			return None;
		}
		let key = reach.key
			^ BasinPlan::spatial_key(seed ^ 0xFA11_0127, reach.path[start]).rotate_left(17)
			^ BasinPlan::spatial_key(seed ^ 0xFA11_0128, reach.path[end]).rotate_left(41);
		Some(Self {
			key,
			reach_key: reach.key,
			from: reach.from,
			to: reach.to,
			upstream_lip: reach.path[start],
			downstream_lip: reach.path[end],
			upstream_level: reach.levels[start],
			downstream_level: reach.levels[end],
			half_width: width,
			depth: reach.depth.clamp(1.0, 30.0),
			runout: (width * 0.75).clamp(24.0, 120.0),
			falloff: (width * 0.35).clamp(12.0, 60.0),
		})
	}

	fn isolated_in(&self, plan: &BasinPlan) -> bool {
		let support = self.bounds();
		if !plan.bounds.contains(support.min) || !plan.bounds.contains(support.max) {
			return false;
		}
		let start = self.upstream_lip;
		let end = self.downstream_lip + self.axis() * self.runout;
		let radius = self.half_width * 1.25 + self.falloff + self.boundary_noise() * 2.0;
		for point in &plan.points {
			let separation = radius + (self.half_width * 2.0).max(80.0);
			if Self::point_distance_squared(point.position, start, end) <= separation * separation {
				return false;
			}
			if point.lake_group.is_some() && point.radii.min_element() > 0.0 {
				// Inflate the actual rotated ellipse, not its mostly-empty AABB.
				// Uniform scaling by 1+pad/min_radius conservatively contains the
				// ellipse's Minkowski sum with the complete fall support radius.
				let radii = point.radii * (1.0 + (radius + 64.0) / point.radii.min_element());
				let (sin, cos) = point.rotation.sin_cos();
				let local = |p: Vec2| {
					let d = p - point.position;
					Vec2::new(cos * d.x + sin * d.y, -sin * d.x + cos * d.y) / radii
				};
				if Self::point_distance_squared(Vec2::ZERO, local(start), local(end)) <= 1.0 {
					return false;
				}
			}
		}
		// Broad lake grading also includes dry basin shoulders and long bed
		// features; those are not hydraulic lake overlap. Protect the wet lobes
		// above, and use actual corridor separation for every unrelated reach.
		for other in plan.reaches.iter().filter(|r| r.key != self.reach_key) {
			if super::corridors::first_collision(
				&[start, end],
				radius,
				&other.path,
				other.channel_half_width + 32.0,
				&[],
			)
			.is_some()
			{
				return false;
			}
		}
		true
	}
}

impl BasinPlan {
	/// Derive sites after all final topology and level solves. Repeating the pass
	/// or changing proposal discovery order leaves the same canonical site list.
	pub fn author_falls(&mut self) {
		let mut candidates = Vec::new();
		for reach in &self.reaches {
			let count = reach.path.len();
			if count < 4
				|| reach.levels.len() != count
				|| reach.terrain_reference.len() != count
				|| !reach.channel_half_width.is_finite()
				|| reach.channel_half_width <= 0.0
				|| !reach.depth.is_finite()
				|| reach.path.iter().any(|p| !p.is_finite())
				|| reach.levels.iter().chain(&reach.terrain_reference).any(|h| !h.is_finite())
				|| reach.path.windows(2).any(|p| p[0].distance(p[1]) < 0.01)
				|| reach.levels.windows(2).any(|h| h[1] > h[0] + 0.001)
			{
				continue;
			}
			let grades: Vec<_> = (0..count - 1)
				.map(|i| {
					(reach.levels[i] - reach.levels[i + 1])
						/ reach.path[i].distance(reach.path[i + 1])
				})
				.collect();
			let mut i = 0;
			while i < grades.len() {
				if grades[i] < 0.45 {
					i += 1;
					continue;
				}
				let start = i;
				while i < grades.len() && grades[i] >= 0.45 {
					i += 1;
				}
				let end = i;
				if start == 0 || end + 1 >= count {
					continue;
				}
				if let Some(site) = Waterfall::from_run(self.seed, reach, start, end)
					.filter(|site| site.isolated_in(self))
				{
					candidates.push(site);
				}
			}
		}
		candidates
			.sort_by(|a, b| b.drop_height().total_cmp(&a.drop_height()).then(a.key.cmp(&b.key)));
		self.falls.clear();
		for site in candidates {
			if self.falls.len() >= 64 {
				break;
			}
			if self
				.falls
				.iter()
				.all(|other| !Waterfall::overlaps(site.bounds(), other.bounds()))
			{
				self.falls.push(site);
			}
		}
		self.falls.sort_by_key(|fall| fall.key);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::basin::BasinPoint;

	fn fixture(offset: Vec2, key: u64) -> BasinReach {
		let path: Vec<_> = [0.0, 100.0, 200.0, 230.0, 330.0, 430.0]
			.into_iter()
			.map(|x| offset + Vec2::new(x, 0.0))
			.collect();
		let levels = vec![120.0, 119.0, 118.0, 78.0, 77.0, 76.0];
		BasinReach {
			sediment: 0.5,
			key,
			from: BasinPointKey(key * 2),
			to: BasinPointKey(key * 2 + 1),
			path: path.clone(),
			levels: levels.clone(),
			terrain_reference: levels.iter().map(|h| h + 6.0).collect(),
			valley_path: path,
			valley_levels: levels.clone(),
			valley_reference: levels,
			channel_bends: Vec::new(),
			channel_half_width: 30.0,
			valley_half_width: 180.0,
			valley_floor_clearance: 4.0,
			valley_side_slope: 0.2,
			valley_sections: Vec::new(),
			grade_falloff: 40.0,
			depth: 4.0,
			contributing_area: 1_000_000.0,
		}
	}

	fn plan() -> BasinPlan {
		let mut plan =
			BasinPlan::empty(Bounds2 { min: Vec2::splat(-1000.0), max: Vec2::splat(3000.0) }, 42);
		plan.reaches = vec![fixture(Vec2::ZERO, 10), fixture(Vec2::new(0.0, 800.0), 20)];
		plan
	}

	#[test]
	fn concentrated_solved_drop_has_stable_semantics_without_regrading() {
		let mut plan = plan();
		let levels: Vec<_> = plan.reaches.iter().map(|r| r.levels.clone()).collect();
		plan.author_falls();
		assert_eq!(plan.falls.len(), 2);
		assert_eq!(plan.reaches.iter().map(|r| r.levels.clone()).collect::<Vec<_>>(), levels);
		let falls = plan.falls.clone();
		plan.reaches.reverse();
		plan.author_falls();
		assert_eq!(plan.falls, falls);
		assert!(falls.iter().all(|fall| fall.drop_height() == 40.0 && fall.axis() == Vec2::X));
	}

	#[test]
	fn narrow_stream_can_drop_across_one_ground_survey_interval() {
		let mut reach = fixture(Vec2::ZERO, 5);
		reach.channel_half_width = 4.0;
		let span = super::super::junctions::SUPPORT_SPACING_M;
		for p in &mut reach.path[3..] {
			p.x += span - 30.0;
		}
		for level in &mut reach.levels[3..] {
			*level -= 15.0;
		}
		reach.terrain_reference.clone_from(&reach.levels);
		assert!(Waterfall::from_run(42, &reach, 2, 3).is_some());
		reach.path[3].x += 1.0;
		assert!(Waterfall::from_run(42, &reach, 2, 3).is_none());
	}

	#[test]
	fn uniform_grade_and_unsupported_or_malformed_drops_do_not_author_falls() {
		let mut plan = plan();
		plan.reaches.truncate(1);
		plan.reaches[0].terrain_reference = vec![100.0; 6];
		plan.author_falls();
		assert!(plan.falls.is_empty());
		plan.reaches[0] = fixture(Vec2::ZERO, 10);
		plan.reaches[0].terrain_reference[2] += 35.0;
		plan.author_falls();
		assert!(plan.falls.is_empty(), "an isolated survey spike is not a fall");
		plan.reaches[0] = fixture(Vec2::ZERO, 10);
		plan.reaches[0].levels = plan.reaches[0].path.iter().map(|p| 600.0 - p.x).collect();
		plan.reaches[0].terrain_reference = plan.reaches[0].levels.clone();
		plan.author_falls();
		assert!(plan.falls.is_empty());
		plan.reaches[0] = fixture(Vec2::ZERO, 10);
		plan.reaches[0].levels.pop();
		plan.author_falls();
		assert!(plan.falls.is_empty());
	}

	#[test]
	fn lake_junction_crossing_and_plan_boundaries_exclude_sites() {
		let mut plan = plan();
		plan.reaches.truncate(1);
		plan.points.push(BasinPoint {
			key: BasinPointKey(90),
			position: Vec2::new(215.0, 0.0),
			surface: 80.0,
			radii: Vec2::splat(100.0),
			rotation: 0.0,
			depth: 4.0,
			contributing_area: 1.0,
			lake_group: Some(90),
		});
		plan.author_falls();
		assert!(plan.falls.is_empty());
		plan.points[0].lake_group = None;
		plan.author_falls();
		assert!(plan.falls.is_empty());
		plan.points.clear();
		plan.reaches.push(fixture(Vec2::new(0.0, 50.0), 20));
		plan.author_falls();
		assert!(plan.falls.is_empty());
		plan.reaches.truncate(1);
		plan.bounds.max.x = 250.0;
		plan.author_falls();
		assert!(plan.falls.is_empty());
	}

	#[test]
	fn falling_stamp_is_bounded_depression_with_downstream_fan() -> anyhow::Result<()> {
		let mut plan = plan();
		plan.author_falls();
		let fall = plan.falls.first().ok_or_else(|| anyhow::anyhow!("fixture fall missing"))?;
		let stamp = fall.stamp();
		let bounds = fall.bounds();
		let middle = (bounds.min + bounds.max) * 0.5;
		for p in [
			Vec2::new(bounds.min.x - 0.1, middle.y),
			Vec2::new(bounds.max.x + 0.1, middle.y),
			Vec2::new(middle.x, bounds.min.y - 0.1),
			Vec2::new(middle.x, bounds.max.y + 0.1),
		] {
			assert_eq!(stamp.modify_elevation(500.0, p.x, p.y), 500.0);
		}
		let p = fall.downstream_lip;
		assert!(stamp.modify_elevation(500.0, p.x, p.y) < fall.downstream_level);
		assert_eq!(stamp.modify_elevation(20.0, p.x, p.y), 20.0);
		let upstream = fall.upstream_lip - fall.axis() * 200.0;
		assert_eq!(stamp.modify_elevation(500.0, upstream.x, upstream.y), 500.0);
		Ok(())
	}

	#[test]
	fn coarse_native_supported_production_drop_is_not_lost_to_fine_sample_limits() {
		// Seed 4096 / reach 1799709524768428801, stations 14..17 from the
		// production survey. The middle drop is 345 m over 628 m, surrounded
		// by 12.6% / 14.9% grades, with an equal native-ground drop.
		let mut plan =
			BasinPlan::empty(Bounds2 { min: Vec2::ZERO, max: Vec2::splat(40960.0) }, 4096);
		let mut reach = fixture(Vec2::ZERO, 10);
		reach.key = 1799709524768428801;
		reach.channel_half_width = 53.472397;
		reach.path = vec![
			Vec2::new(6238.0576, 37424.344),
			Vec2::new(5654.8438, 37491.08),
			Vec2::new(5031.184, 37562.438),
			Vec2::new(4890.0205, 37607.07),
		];
		reach.levels = vec![160.04436, 86.349434, -259.00922, -281.01727];
		reach.terrain_reference = vec![184.62547, 92.349434, -253.00922, -299.02484];
		let levels = reach.levels.clone();
		plan.reaches.push(reach);
		plan.author_falls();
		assert_eq!(plan.falls.len(), 1);
		assert_eq!(plan.reaches[0].levels, levels);
		assert!(plan.falls[0].drop_height() > 340.0);
		assert_eq!(plan.falls[0].upstream_lip, plan.reaches[0].path[1]);
		assert_eq!(plan.falls[0].downstream_lip, plan.reaches[0].path[2]);
	}

	#[test]
	fn empty_corners_of_lake_and_reach_bounds_do_not_hide_isolated_falls() {
		let mut plan = plan();
		plan.reaches.truncate(1);
		plan.points.push(BasinPoint {
			key: BasinPointKey(90),
			position: Vec2::new(440.0, -150.0),
			surface: 80.0,
			radii: Vec2::new(200.0, 30.0),
			rotation: std::f32::consts::FRAC_PI_4,
			depth: 4.0,
			contributing_area: 1.0,
			lake_group: Some(90),
		});
		let mut other = fixture(Vec2::ZERO, 20);
		other.path = vec![Vec2::new(300.0, 250.0), Vec2::new(650.0, -100.0)];
		other.levels = vec![100.0, 90.0];
		other.terrain_reference = vec![106.0, 96.0];
		plan.reaches.push(other);
		plan.author_falls();
		assert_eq!(
			plan.falls.len(),
			1,
			"actual wet geometry is separated despite overlapping AABBs"
		);
		plan.points[0].position = Vec2::new(215.0, 0.0);
		plan.author_falls();
		assert!(plan.falls.is_empty(), "actual lake overlap remains excluded");
		plan.points.clear();
		plan.reaches[1].path = vec![Vec2::new(210.0, -300.0), Vec2::new(210.0, 300.0)];
		plan.author_falls();
		assert!(plan.falls.is_empty(), "actual corridor crossing remains excluded");
	}
}
