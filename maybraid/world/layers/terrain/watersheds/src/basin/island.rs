//! Child catchments are resolved once, against the parent's graded relief.
//! Only enclosed land can send flow back to this water body. The upstream
//! regional accounting already includes rainfall on the island.
use super::{BasinLakeGrade, BasinPlan};
use crate::{
	nodes_from_polyline, Ellipse, HydroElevation, HydroFootprint, HydroNode, HydroParams,
	HydroPrimitive, RadialBowl,
};
use bevy_math::Vec2;
use std::{cmp::Reverse, collections::BinaryHeap};

const MAX_GRID_SIDE: usize = 240;
const LOCAL_SIDE: usize = 80;
const MAX_ISLANDS: usize = 12;
const LOCAL_PITCH_M: f32 = 55.0;
const CUT_COST: f32 = 32.0;
const PROFILE_PITCH_M: f32 = 30.0;
const BEND_SCALE_M: f32 = 150.0;
const SOURCE_AREA_M2: f32 = 150_000.0;
const MAX_POND_CUT_M: f32 = 25.0;
const RIM_SAMPLES: usize = 16;
const POND_WARP_M: f32 = 12.0;
const POND_ASPECT: f32 = 0.72;
const BANK_WIDTH_M: f32 = 8.0;
const BANK_FALLOFF_M: f32 = 55.0;
const MIN_PITCH_M: f32 = 90.0;
const MIN_LAKE_SPAN_M: f32 = 6_000.0;
const MIN_LAND_M2: f32 = 480_000.0;
const MIN_RUNOFF_M2: f32 = 85_000.0;
const MIN_HEAD_M: f32 = 10.0;
const MIN_LENGTH_M: f32 = 360.0;
const MAX_COURSES: usize = 16;
const OUTLET_SPACING_M: f32 = 600.0;
const HALF_WIDTH_M: f32 = 12.0;
const MIN_CUT_M: f32 = 2.0;
const POND_RADIUS_M: f32 = 78.0;
const CHANNEL_CLEARANCE_M: f32 = 2.5;
const NECK_BUFFER_M: f32 = 240.0;

/// A child has its own water level until its last station, which is a
/// receiving point in the parent. Area is a subset of the parent's area.
#[derive(Debug, Clone)]
pub struct IslandStream {
	pub key: u64,
	pub path: Vec<Vec2>,
	pub levels: Vec<f32>,
	pub area: f32,
	pub pond: bool,
}

impl IslandStream {
	fn centerline(mut path: Vec<Vec2>, mouth: Vec2, key: u64) -> Vec<Vec2> {
		// Round raster turns before sampling the hydraulic profile.
		let raw = path.clone();
		for (i, w) in raw.windows(3).enumerate() {
			path[i + 1] = 0.5 * w[1] + 0.25 * (w[0] + w[2]);
		}
		let mut course = vec![path[0]];
		for w in path.windows(2) {
			let count = (w[0].distance(w[1]) / PROFILE_PITCH_M).ceil() as usize;
			for k in 1..=count {
				course.push(w[0].lerp(w[1], k as f32 / count as f32));
			}
		}
		// Perturb within a single survey cell, then relax turns while
		// keeping the source and the receiving point exactly pinned.
		let bend = terrain_stamps::RegionNoise::from_seed(
			key as u32,
			BEND_SCALE_M.recip(),
			LOCAL_PITCH_M * 0.6,
		);
		let axis = (mouth - course[0]).normalize_or_zero().perp();
		let source = course[0];
		for p in &mut course {
			let fade = (p.distance(source).min(p.distance(mouth)) / BEND_SCALE_M).min(1.0);
			*p += axis * fade * bend.sample_boundary(*p);
		}
		for _ in 0..3 {
			let before = course.clone();
			for (i, w) in before.windows(3).enumerate() {
				course[i + 1] = 0.5 * w[1] + 0.25 * (w[0] + w[2]);
			}
		}
		course
	}

	fn solve(
		key: u64,
		mut course: Vec<Vec2>,
		area: f32,
		sea: f32,
		sample: &impl Fn(Vec2) -> f32,
	) -> Option<Self> {
		let source = course[0];
		let mut levels = Vec::new();
		let mut previous = f32::INFINITY;
		let mut reached_water = false;
		for &p in &course {
			let bed = sample(p);
			let level = (bed - MIN_CUT_M).min(previous).max(sea);
			levels.push(level);
			previous = level;
			if bed <= sea {
				reached_water = true;
				break;
			}
		}
		course.truncate(levels.len());
		if !reached_water
			|| levels[0] < sea + MIN_HEAD_M
			|| levels.last() != Some(&sea)
			|| course[0].distance(*course.last().unwrap()) < MIN_LENGTH_M
		{
			return None;
		}
		// A pond requires an enclosing headwall. Its flat throat ends
		// before the first sloping section of the channel.
		let mut pond = false;
		if area >= SOURCE_AREA_M2 {
			let spill = course.iter().position(|p| p.distance(source) >= POND_RADIUS_M)?;
			let rim = (0..RIM_SAMPLES)
				.map(|i| {
					let axis =
						Vec2::from_angle(i as f32 * std::f32::consts::TAU / RIM_SAMPLES as f32);
					sample(source + axis * POND_RADIUS_M)
				})
				.fold(f32::INFINITY, f32::min);
			let water = levels[spill].min(rim - MIN_CUT_M);
			if water > sea + MIN_HEAD_M && levels[0] - water <= MAX_POND_CUT_M {
				for level in &mut levels {
					*level = level.min(water);
				}
				pond = true;
			}
		}
		Some(Self { key, path: course, levels, area, pond })
	}

	pub(super) fn valid(&self, sea: f32) -> bool {
		self.path.len() >= 2
			&& self.path.len() == self.levels.len()
			&& self.path.iter().all(|p| p.is_finite())
			&& self.levels.last() == Some(&sea)
			&& self.levels.iter().all(|z| z.is_finite())
			&& self.levels.windows(2).all(|z| z[0] >= z[1])
			&& self.area.is_finite()
			&& self.area > 0.0
	}

	pub fn nodes(&self, parent: u64) -> Vec<HydroNode> {
		let mut params = HydroParams::default();
		params.rim.width = BANK_WIDTH_M;
		params.apron.width = BANK_FALLOFF_M;
		params.shore_blend = 3.0;
		params.rim_apron_blend = 2.0;
		let width = HALF_WIDTH_M * (self.area / MIN_RUNOFF_M2).sqrt().clamp(1.0, 2.5);
		let mut nodes =
			nodes_from_polyline(&self.path, &self.levels, width, 4.0, &params, 0.0, None);
		HydroNode::apply_river_topology(&mut nodes, self.key, self.key, parent);
		HydroNode::apply_river_sections(
			&mut nodes,
			&self.path,
			self.area,
			Vec2::ZERO,
			self.key as u32,
		);
		for (i, node) in nodes.iter_mut().enumerate() {
			node.downstream = (self.path[i + 1] - self.path[i]).try_normalize();
			node.contributing_area = self.area;
		}
		if self.pond {
			// The longest possible warped radius stays inside the flat throat.
			let radius = POND_RADIUS_M - POND_WARP_M / POND_ASPECT;
			params.boundary_noise = Some(terrain_stamps::RegionNoise::from_seed(
				self.key as u32,
				BANK_FALLOFF_M.recip(),
				POND_WARP_M,
			));
			nodes.push(HydroNode::new(
				HydroPrimitive {
					footprint: HydroFootprint::Ellipse(Ellipse {
						center: self.path[0],
						radii: Vec2::new(radius, POND_ASPECT * radius),
						rotation: (self.path[1] - self.path[0]).to_angle(),
					}),
					elevation: HydroElevation::Radial(RadialBowl {
						surface: self.levels[0],
						center_depth: 8.0,
					}),
					influence_pad: 0.0,
				},
				params,
				0.0,
			));
		}
		for node in &mut nodes {
			node.body_key = Some(self.key);
			node.receiving_body = Some(parent);
			node.reserved_clearance = CHANNEL_CLEARANCE_M;
		}
		nodes
	}
}

struct Survey {
	origin: Vec2,
	pitch: f32,
	width: usize,
	heights: Vec<f32>,
	sea: f32,
}

impl Survey {
	fn refined_routes(
		&self,
		bowls: &[Ellipse],
		sample: &impl Fn(Vec2) -> f32,
	) -> Vec<(f32, Vec<Vec2>)> {
		// Spend the fine sampling budget only on the largest enclosed
		// components. Recheck their coastline at the finer resolution.
		let mut islands = self.islands();
		islands.sort_by_key(|c| Reverse(c.len()));
		let mut routes = Vec::new();
		for component in islands.into_iter().take(MAX_ISLANDS) {
			let mut min = Vec2::splat(f32::INFINITY);
			let mut max = Vec2::splat(f32::NEG_INFINITY);
			for i in component {
				min = min.min(self.position(i));
				max = max.max(self.position(i));
			}
			let pad = Vec2::splat(2.0 * self.pitch);
			let origin = min - pad;
			let extent = max + pad - origin;
			let step = LOCAL_PITCH_M.max(extent.max_element() / LOCAL_SIDE as f32);
			let dims = (extent / step).ceil().as_uvec2();
			let mut local = Survey {
				origin,
				pitch: step,
				width: dims.x as usize,
				sea: self.sea,
				heights: Vec::new(),
			};
			for i in 0..(dims.x * dims.y) as usize {
				let p = local.position(i);
				let inside = bowls.iter().any(|b| b.radial_norm(p) < 1.0);
				local.heights.push(if inside { sample(p) } else { f32::INFINITY });
			}
			routes.extend(local.routes());
		}
		routes.sort_by(|a, b| b.0.total_cmp(&a.0));
		routes
	}

	fn position(&self, i: usize) -> Vec2 {
		self.origin + self.pitch * Vec2::new((i % self.width) as f32, (i / self.width) as f32)
	}

	fn neighbors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
		let w = self.width;
		[
			i.wrapping_sub(w + 1),
			i.wrapping_sub(w),
			i.wrapping_sub(w - 1),
			i.wrapping_sub(1),
			i + 1,
			i + w - 1,
			i + w,
			i + w + 1,
		]
		.into_iter()
		.filter(move |&j| j < self.heights.len() && (j % w).abs_diff(i % w) <= 1)
	}

	// A dry diagonal is a land bridge. Touching the unsurveyed exterior
	// disqualifies the entire component, including thin peninsulas.
	fn islands(&self) -> Vec<Vec<usize>> {
		let mut seen = vec![false; self.heights.len()];
		let mut result = Vec::new();
		for i in 0..seen.len() {
			if seen[i] || !self.heights[i].is_finite() || self.heights[i] <= self.sea {
				continue;
			}
			seen[i] = true;
			let mut component = vec![i];
			let mut enclosed = true;
			let mut cursor = 0;
			while cursor < component.len() {
				let p = component[cursor];
				cursor += 1;
				if self.neighbors(p).count() != 8 {
					enclosed = false;
				}
				for j in self.neighbors(p) {
					if !self.heights[j].is_finite() {
						enclosed = false;
					} else if !seen[j] && self.heights[j] > self.sea {
						component.push(j);
						seen[j] = true;
					}
				}
			}
			if enclosed && component.len() as f32 * self.pitch.powi(2) >= MIN_LAND_M2 {
				result.push(component);
			}
		}
		result
	}

	/// Grow a least-cost forest inland from every shore. Penalize cuts
	/// through divides, then accumulate runoff in reverse settlement order.
	/// Positive costs give every cell a unique, earlier receiver.
	fn routes(&self) -> Vec<(f32, Vec<Vec2>)> {
		let mut queue = BinaryHeap::new();
		let count = self.heights.len();
		let mut cost = vec![f32::INFINITY; count];
		let mut next = vec![usize::MAX; count];
		let mut area = vec![self.pitch.powi(2); count];
		let mut upstream = vec![None; count];
		for i in self.islands().into_iter().flatten() {
			if let Some(j) = self
				.neighbors(i)
				.filter(|&j| self.heights[j] <= self.sea)
				.min_by(|&a, &b| self.heights[a].total_cmp(&self.heights[b]))
			{
				cost[i] = 0.0;
				next[i] = j;
				queue.push(Reverse((0u32, i)));
			}
		}
		let mut order = Vec::new();
		while let Some(Reverse((bits, i))) = queue.pop() {
			if bits != cost[i].to_bits() {
				continue;
			}
			// Follow the steepest available descent. In depressions
			// retain the least-cost spill path to an earlier receiver.
			if cost[i] > 0.0 {
				let slope = |j: usize| {
					(self.heights[i] - self.heights[j])
						/ self.position(i).distance(self.position(j))
				};
				if let Some(j) = self
					.neighbors(i)
					.filter(|&j| cost[j] < cost[i] && self.heights[j] < self.heights[i])
					.max_by(|&a, &b| slope(a).total_cmp(&slope(b)))
				{
					next[i] = j;
				}
			}
			order.push(i);
			for j in self.neighbors(i) {
				if self.heights[j] <= self.sea || !self.heights[j].is_finite() {
					continue;
				}
				let cut = (self.heights[i] - self.heights[j]).max(0.0);
				let candidate =
					cost[i] + self.position(i).distance(self.position(j)) + cut * CUT_COST;
				if candidate < cost[j] {
					cost[j] = candidate;
					next[j] = i;
					queue.push(Reverse((candidate.to_bits(), j)));
				}
			}
		}
		let mut mouths = Vec::new();
		for &i in order.iter().rev() {
			let j = next[i];
			if self.heights[j] <= self.sea {
				if area[i] >= MIN_RUNOFF_M2 {
					mouths.push(i);
				}
			} else {
				area[j] += area[i];
				if upstream[j].is_none_or(|k| area[i] > area[k]) {
					upstream[j] = Some(i);
				}
			}
		}
		mouths.sort_by(|&i, &j| area[j].total_cmp(&area[i]));
		let mut routes = Vec::new();
		for i in mouths {
			let mut path = vec![self.position(next[i]), self.position(i)];
			let mut source = i;
			while let Some(j) = upstream[source] {
				source = j;
				path.push(self.position(j));
			}
			if path.len() < 3
				|| self.heights[source] < self.sea + MIN_HEAD_M
				|| path[0].distance(*path.last().unwrap()) < MIN_LENGTH_M
			{
				continue;
			}
			path.reverse();
			routes.push((area[i], path));
		}
		routes
	}
}

impl BasinPlan {
	pub(super) fn survey_islands(
		&self,
		grade: &mut BasinLakeGrade,
		group: u64,
		sea: f32,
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
		let routes = grid.refined_routes(&bowls, &sample);
		for (area, path) in routes {
			if grade.streams.len() >= MAX_COURSES {
				break;
			}
			let mouth = *path.last().unwrap();
			if grade
				.streams
				.iter()
				.any(|s| s.path.iter().any(|p| p.distance(mouth) < OUTLET_SPACING_M))
			{
				continue;
			}
			let key = Self::spatial_key(self.seed, path[0]) | 1;
			let course = IslandStream::centerline(path, mouth, key);
			if course.iter().any(|&p| reserved(p))
				|| course.iter().any(|p| {
					grade
						.streams
						.iter()
						.any(|s| s.path.iter().any(|q| p.distance(*q) < NECK_BUFFER_M))
				}) {
				continue;
			}
			if let Some(stream) = IslandStream::solve(key, course, area, sea, &sample) {
				grade.streams.push(stream);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn diagonal_land_bridge_and_unresolved_shore_exclude_peninsulas() {
		let mut grid = Survey {
			origin: Vec2::ZERO,
			width: 15,
			pitch: 200.0,
			heights: vec![-4.0; 225],
			sea: 0.0,
		};
		for z in 3..12 {
			for x in 3..12 {
				grid.heights[z * 15 + x] = 100.0;
			}
		}
		assert_eq!(grid.islands().len(), 1);
		assert!(!grid.routes().is_empty());
		grid.heights[32] = f32::INFINITY;
		assert!(grid.islands().is_empty());
		for i in 0..3 {
			grid.heights[i * 16] = 1.0;
		}
		assert!(grid.islands().is_empty());
		assert!(grid.routes().is_empty());
	}

	#[test]
	fn nested_water_replaces_only_its_parent_and_protects_the_mouth() {
		let island = IslandStream {
			key: 11,
			path: vec![Vec2::ZERO, Vec2::X * 100.0, Vec2::X * 300.0],
			levels: vec![70.0, 70.0, 10.0],
			area: 500_000.0,
			pond: true,
		};
		let sea = HydroNode::new(
			HydroPrimitive {
				footprint: HydroFootprint::Ellipse(Ellipse {
					center: Vec2::ZERO,
					radii: Vec2::splat(1000.0),
					rotation: 0.0,
				}),
				elevation: HydroElevation::Radial(RadialBowl { surface: 10.0, center_depth: 60.0 }),
				influence_pad: 0.0,
			},
			HydroParams::default(),
			0.0,
		)
		.with_body_key(8)
		.with_residual(crate::ResidualBackfill::ellipse(Vec2::ZERO, Vec2::splat(4000.0), 1.0));
		let nodes = island.nodes(8);
		let mut refs: Vec<_> = nodes.iter().chain([&sea]).collect();
		for _ in 0..2 {
			for (x, z, expected) in
				[(0.0, 30.0, 70.0), (200.0, 0.0, 40.0), (300.0, 0.0, 10.0), (300.0, 80.0, 10.0)]
			{
				let p = Vec2::new(x, z);
				assert_eq!(HydroNode::blend_surface_elevation(&refs, p), Some(expected));
				if z == 0.0 {
					assert!(HydroNode::elevation_blend(&refs, 90.0, p) < expected);
				}
			}
			refs.reverse();
		}
		let unrelated = sea.clone().with_body_key(13);
		refs.push(&unrelated);
		assert_eq!(HydroNode::blend_surface_elevation(&refs, Vec2::ZERO), Some(10.0));
	}
}
