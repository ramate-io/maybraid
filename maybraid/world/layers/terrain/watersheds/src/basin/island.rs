//! Survey enclosed land at two scales, then trace runoff into the parent.
//! Parent grading, rainfall and water level are immutable during this pass.
use super::{
	BasinLakeGrade, BasinPlan, BasinPlanningConfig, BasinPoint, BasinPointKey, BasinReach,
};
use crate::Ellipse;
use bevy_math::Vec2;
use procedural_common::Bounds2;
mod survey;
use survey::Survey;
use terrain_stamps::RegionNoise;

const MAX_GRID_SIDE: usize = 200;
const LOCAL_SIDE: usize = 72;
const MAX_ISLANDS: usize = 8;
const LOCAL_PITCH_M: f32 = 50.0;
const MIN_PITCH_M: f32 = 100.0;
const MIN_LAKE_SPAN_M: f32 = 6000.0;
const MIN_LAND_M2: f32 = 350_000.0;
const CUT_COST: f32 = 32.0;
const MIN_RUNOFF_M2: f32 = 55_000.0;
const BRANCH_AREA_M2: f32 = 18_000.0;
const MIN_HEAD_M: f32 = 10.0;
const MIN_LENGTH_M: f32 = 300.0;
const MAX_REACHES: usize = 32;
const MAX_BRANCHES: usize = 9;
const CHANNEL_SCALE: f32 = 0.35;
const NECK_BUFFER_M: f32 = 240.0;
const SEPARATION_M: f32 = 160.0;
const SOURCE_CUT_M: f32 = 3.0;
const PROFILE_PITCH_M: f32 = 30.0;
const BEND_WAVELENGTH_M: f32 = 155.0;
const BEND_OFFSET_M: f32 = 29.0;
const POND_RUNOFF_M2: f32 = 40_000.0;
const POND_RIM_SAMPLES: usize = 16;
const MAX_POND_CUT_M: f32 = 10.0;
const POND_RADIUS_PER_ROOT_AREA: f32 = 0.22;
const MAX_POND_RADIUS_M: f32 = 80.0;
const POND_DEPTH_RATIO: f32 = 0.14;
const TURN_STRENGTH: f32 = 0.65;

struct Outlet {
	runoff: f32,
	mouth: Vec2,
	branches: Vec<Branch>,
}

struct Branch {
	path: Vec<Vec2>,
	/// Incoming rainfall before subtracting the two or more upstream arms.
	runoff: f32,
}

impl Outlet {
	fn plan(
		&self,
		seed: u32,
		bounds: Bounds2,
		sea: f32,
		config: &BasinPlanningConfig,
		sample: &impl Fn(Vec2) -> f32,
	) -> Option<BasinPlan> {
		let id = |p| BasinPointKey(BasinPlan::spatial_key(seed, p));
		// Resolve the shore on the curved outlet before fixing its graph key.
		// The survey emits branches from the mouth upstream. A depressed
		// arm can drain by diffuse runoff without supporting an open stream
		// over the sill. Its area stays in the receiving branch.
		let mut courses: Vec<(&Branch, Vec<Vec2>)> = Vec::new();
		let mut mouth = self.mouth;
		for branch in &self.branches {
			let join = *branch.path.last()?;
			let downstream = courses
				.iter()
				.find(|(b, _)| b.path[0] == join)
				.map(|(b, _)| (b.path[1] - join).normalize_or_zero());
			if join != self.mouth && downstream.is_none() {
				continue;
			}
			let mut path = branch.course(seed, downstream);
			if path.len() > config.max_path_vertices.clamp(2, 192) {
				return None;
			}
			let shore = path.iter().position(|&p| sample(p) <= sea);
			if join == self.mouth {
				let end = shore?;
				if end == 0 {
					return None;
				}
				mouth = path[end];
				path.truncate(end + 1);
			} else {
				let stage = (sample(join) - SOURCE_CUT_M).max(sea);
				if shore.is_some() || path.iter().any(|&p| sample(p) + SOURCE_CUT_M < stage) {
					continue;
				}
			}
			courses.push((branch, path));
		}
		let outlet = id(mouth);
		let mut plan = BasinPlan::empty(bounds, (outlet.0 >> 32) as u32);
		plan.closed = false;
		plan.candidate_outlets.push(outlet);
		let point = |position, surface, contributing_area| BasinPoint {
			key: id(position),
			position,
			surface,
			contributing_area,
			lake_group: None,
			radii: Vec2::ZERO,
			rotation: 0.0,
			depth: 0.0,
		};
		plan.points.push(point(mouth, sea, 0.0));
		for (branch, path) in &courses {
			let source = path[0];
			let join = *path.last()?;
			let incoming: f32 = courses
				.iter()
				.filter(|(_, p)| p.last() == Some(&source))
				.map(|(b, _)| b.runoff)
				.sum();
			let surface = (sample(source) - SOURCE_CUT_M).max(sea);
			let mut head = point(source, surface, (branch.runoff - incoming).max(0.0));
			if incoming == 0.0 && branch.runoff >= POND_RUNOFF_M2 {
				Self::survey_pond(&mut head, path, sea, sample);
			}
			plan.points.push(head);
			plan.reaches.push(BasinReach::proposed(id(source), id(join), path.clone()));
		}
		if plan.points.iter().all(|p| p.surface < sea + MIN_HEAD_M) {
			return None;
		}
		let local = BasinPlanningConfig { hierarchical: false, ..config.clone() };
		plan.solve_channels(&local, sample, CHANNEL_SCALE);
		plan.author_falls();
		let total = plan.points.iter().find(|p| p.key == outlet)?.contributing_area;
		(plan.is_valid() && (total - self.runoff).abs() <= self.runoff * 1e-5).then_some(plan)
	}

	/// Size a possible headwater pond by runoff. Only a containing rim and
	/// a long enough spillway can hold a flat surface above the sea.
	fn survey_pond(head: &mut BasinPoint, path: &[Vec2], sea: f32, sample: &impl Fn(Vec2) -> f32) {
		let radius =
			(head.contributing_area.sqrt() * POND_RADIUS_PER_ROOT_AREA).min(MAX_POND_RADIUS_M);
		let spill = radius + super::lake::MOUTH_PAD + PROFILE_PITCH_M;
		if path[0].distance(*path.last().unwrap_or(&path[0])) < 2.0 * spill {
			return;
		}
		let rim = (0..POND_RIM_SAMPLES)
			.map(|i| {
				let dir =
					Vec2::from_angle(std::f32::consts::TAU * i as f32 / POND_RIM_SAMPLES as f32);
				sample(head.position + dir * radius)
			})
			.fold(f32::INFINITY, f32::min);
		let low = path
			.iter()
			.take_while(|p| p.distance(head.position) < spill)
			.map(|&p| sample(p))
			.fold(rim, f32::min);
		let level = low - SOURCE_CUT_M;
		if level > sea + MIN_HEAD_M && head.surface - level <= MAX_POND_CUT_M {
			// Narrow a pond where the surrounding relief requires deeper excavation.
			let aspect = 0.94 - 0.38 * (head.surface - level) / MAX_POND_CUT_M;
			head.surface = level;
			head.radii = Vec2::new(radius, radius * aspect);
			head.rotation = (path[1] - path[0]).to_angle();
			head.depth = radius * POND_DEPTH_RATIO;
			head.lake_group = Some(head.key.0 | super::lake::GROUP_SLOT);
		}
	}
}

impl Branch {
	fn course(&self, seed: u32, downstream: Option<Vec2>) -> Vec<Vec2> {
		let mut path = self.path.clone();
		// Pin every junction while rounding off grid corners.
		for _ in 0..2 {
			let original = path.clone();
			for (i, w) in original.windows(3).enumerate() {
				path[i + 1] = w[1].lerp(w[0].midpoint(w[2]), 0.5);
			}
		}
		let mut course = vec![path[0]];
		for w in path.windows(2) {
			let steps = (w[0].distance(w[1]) / PROFILE_PITCH_M).ceil() as usize;
			for k in 1..steps {
				course.push(w[0].lerp(w[1], k as f32 / steps as f32));
			}
			course.push(w[1]);
		}
		// Smooth lateral displacement stays inside one fine survey cell.
		// Ease the incoming branch toward the receiving flow at its mouth.
		let key = BasinPlan::spatial_key(seed, path[0]);
		let bend = RegionNoise::from_seed(key as u32, BEND_WAVELENGTH_M.recip(), BEND_OFFSET_M);
		let end = path[path.len() - 1];
		let normal = (end - path[0]).normalize_or_zero().perp();
		for p in &mut course {
			let d = p.distance(end);
			let fade = (d.min(p.distance(path[0])) / LOCAL_PITCH_M).min(1.0);
			let turn = downstream.map_or(0.0, |out| {
				-normal.dot(out) * d * TURN_STRENGTH * (1.0 - d / BEND_WAVELENGTH_M).max(0.0)
			});
			*p += normal
				* (fade * bend.sample_boundary(*p)
					+ turn * (p.distance(path[0]) / LOCAL_PITCH_M).min(1.0));
		}
		course
	}
}

impl BasinPlan {
	pub(super) fn survey_islands(
		&self,
		grade: &mut BasinLakeGrade,
		group: u64,
		sea: f32,
		config: &BasinPlanningConfig,
		height: &impl Fn(Vec2) -> f32,
	) {
		let bowls: Vec<_> = self
			.points
			.iter()
			.filter(|p| p.lake_group == Some(group) && p.radii.min_element() > 0.0)
			.map(|p| Ellipse { center: p.position, radii: p.radii, rotation: p.rotation })
			.collect();
		let mut lo = Vec2::splat(f32::INFINITY);
		let mut hi = Vec2::splat(f32::NEG_INFINITY);
		for bowl in &bowls {
			let (a, b) = bowl.aabb();
			lo = lo.min(a);
			hi = hi.max(b);
		}
		let span = (hi - lo).max_element();
		if span < MIN_LAKE_SPAN_M {
			return;
		}
		let pitch = (span / MAX_GRID_SIDE as f32).max(MIN_PITCH_M);
		let size = ((hi - lo) / pitch).ceil().as_uvec2();
		let width = size.x as usize;
		let mut grid = Survey {
			origin: lo + Vec2::splat(0.5 * pitch),
			width,
			pitch,
			sea,
			heights: Vec::with_capacity(width * size.y as usize),
		};
		let floor = grade.modulation(&self.points);
		let bed: Vec<_> = grade.bed_features.iter().map(|b| b.modulation()).collect();
		let sample = |p: Vec2| {
			let base = floor.modify_elevation(height(p), p.x, p.y);
			bed.iter().fold(base, |h, m| m.modify_elevation(h, p.x, p.y))
		};
		for i in 0..width * size.y as usize {
			let p = grid.position(i);
			let inside = bowls.iter().any(|b| b.radial_norm(p) < 1.0);
			grid.heights.push(if inside { sample(p) } else { f32::INFINITY });
		}
		// Keep the submerged necks and preexisting regional channels intact.
		let near = |p: Vec2, a: Vec2, b: Vec2, r: f32| {
			let d = b - a;
			let t = ((p - a).dot(d) / d.length_squared().max(1.0)).clamp(0.0, 1.0);
			p.distance_squared(a + t * d) < r * r
		};
		let reserved = |p: Vec2| {
			bowls.iter().any(|b| near(p, grade.center, b.center, NECK_BUFFER_M))
				|| self.reaches.iter().any(|r| {
					r.path
						.windows(2)
						.any(|w| near(p, w[0], w[1], r.channel_half_width + NECK_BUFFER_M))
				})
		};
		// Resolution and network budgets are independent. Reserve existing
		// outlets before considering smaller neighboring catchments.
		let mut remaining = MAX_REACHES;
		for route in grid.refined_routes(&bowls, &sample) {
			if remaining == 0 {
				break;
			}
			if route.branches.len() > remaining {
				continue;
			}
			let occupied = |p: Vec2| {
				reserved(p)
					|| grade
						.catchments
						.iter()
						.flat_map(|c| &c.reaches)
						.any(|r| r.path.windows(2).any(|w| near(p, w[0], w[1], SEPARATION_M)))
			};
			if route.branches.iter().flat_map(|b| &b.path).any(|&p| occupied(p)) {
				continue;
			}
			let Some(child) = route.plan(self.seed, self.bounds, sea, config, &sample) else {
				continue;
			};
			if child.hydraulic_body_key() == self.hydraulic_body_key()
				|| child
					.reaches
					.iter()
					.flat_map(|r| &r.path)
					.any(|&p| occupied(p) || !bowls.iter().any(|b| b.radial_norm(p) < 1.0))
			{
				continue;
			}
			remaining -= child.reaches.len();
			grade.catchments.push(child);
		}
	}
}
