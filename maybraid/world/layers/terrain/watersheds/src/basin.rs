//! Bounded, immutable drainage proposals and their canonical resolved graph.
//!
//! The planner samples only its supplied regional evaluator. Growth keys and
//! flow direction are independent: proposals survey local sinks; the owning
//! complex joins them, then solves shared levels and accumulated catchment.

use bevy_math::Vec2;
use procedural_common::Bounds2;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BasinPointKey(pub u64);

#[derive(Debug, Clone)]
pub struct BasinPoint {
	pub key: BasinPointKey,
	pub position: Vec2,
	pub surface: f32,
	pub radii: Vec2,
	pub rotation: f32,
	pub depth: f32,
	pub contributing_area: f32,
	pub lake_group: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct BasinReach {
	pub key: u64,
	pub from: BasinPointKey,
	pub to: BasinPointKey,
	pub path: Vec<Vec2>,
	pub levels: Vec<f32>,
	pub channel_half_width: f32,
	pub valley_half_width: f32,
	pub grade_falloff: f32,
	pub depth: f32,
	pub contributing_area: f32,
}

impl BasinReach {
	/// Split at the hydraulic union's mouth and hold its exact level while
	/// inside the lake. A graded segment must not slope across a flat lobe.
	fn grade_between(&mut self, from: &BasinPoint, to: &BasinPoint, points: &[BasinPoint]) {
		let length: f32 = self.path.windows(2).map(|p| p[0].distance(p[1])).sum();
		let interval = |group: Option<u64>| -> Option<(f32, f32)> {
			let group = group?;
			let mut entry = f32::INFINITY;
			let mut exit = f32::NEG_INFINITY;
			let mut prefix = 0.0;
			for segment in self.path.windows(2) {
				let axis = segment[1] - segment[0];
				let segment_length = axis.length();
				for point in points
					.iter()
					.filter(|p| p.lake_group == Some(group) && p.radii.min_element() > 0.0)
				{
					let radii = point.radii + Vec2::splat(self.channel_half_width + 64.0);
					let (sin, cos) = point.rotation.sin_cos();
					let local = |v: Vec2| Vec2::new(cos * v.x + sin * v.y, -sin * v.x + cos * v.y);
					let p = local(segment[0] - point.position) / radii;
					let d = local(axis) / radii;
					let a = d.length_squared();
					let b = 2.0 * p.dot(d);
					let c = p.length_squared() - 1.0;
					let discriminant = b * b - 4.0 * a * c;
					if a <= 1e-10 || discriminant < 0.0 {
						continue;
					}
					let lo = (-b - discriminant.sqrt()) / (2.0 * a);
					let hi = (-b + discriminant.sqrt()) / (2.0 * a);
					if lo > 1.0 || hi < 0.0 {
						continue;
					}
					entry = entry.min(prefix + lo.max(0.0) * segment_length);
					exit = exit.max(prefix + hi.min(1.0) * segment_length);
				}
				prefix += segment_length;
			}
			entry.is_finite().then_some((entry, exit))
		};
		let start = interval(from.lake_group).map(|(_, exit)| exit).unwrap_or(0.0);
		let end = interval(to.lake_group)
			.map(|(entry, _)| entry)
			.unwrap_or(length)
			.max(start + 0.001);
		let original = self.path.clone();
		let mut path = vec![original[0]];
		let mut prefix = 0.0;
		for segment in original.windows(2) {
			let segment_length = segment[0].distance(segment[1]);
			for cut in [start, end] {
				if cut > prefix + 0.01 && cut < prefix + segment_length - 0.01 {
					path.push(
						segment[0] + (segment[1] - segment[0]) * ((cut - prefix) / segment_length),
					);
				}
			}
			path.push(segment[1]);
			prefix += segment_length;
		}
		self.path = path;
		let mut distance = 0.0;
		self.levels = self
			.path
			.iter()
			.enumerate()
			.map(|(k, _)| {
				if k > 0 {
					distance += self.path[k - 1].distance(self.path[k]);
				}
				let t = ((distance - start) / (end - start)).clamp(0.0, 1.0);
				from.surface + (to.surface - from.surface) * t
			})
			.collect();
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BasinFeatureKind {
	Lake,
	River,
	DryValley,
}

/// A reproducible logical slot, independent of proposal discovery order.
#[derive(Debug, Clone)]
pub struct BasinFeature {
	pub slot: u32,
	pub body_key: u64,
	pub kind: BasinFeatureKind,
	pub point_keys: Vec<BasinPointKey>,
	pub reach_keys: Vec<u64>,
	pub max_effect_bounds: Bounds2,
}

#[derive(Debug, Clone)]
pub struct BasinPlan {
	pub seed: u32,
	pub bounds: Bounds2,
	pub points: Vec<BasinPoint>,
	pub reaches: Vec<BasinReach>,
	pub candidate_outlets: Vec<BasinPointKey>,
	pub features: Vec<BasinFeature>,
	pub closed: bool,
}

/// Explicit work and geometric limits; no fine terrain or adaptive retries.
#[derive(Debug, Clone)]
pub struct BasinPlanningConfig {
	pub enabled: bool,
	pub allocation_size: f32,
	pub allocations_per_axis: u32,
	pub max_candidates: usize,
	pub max_path_vertices: usize,
	pub min_grade: f32,
	pub lake_radius: f32,
	pub correction_reserve: f32,
	pub closed_lake_fraction: f32,
}

impl Default for BasinPlanningConfig {
	fn default() -> Self {
		Self {
			enabled: true,
			allocation_size: 10_240.0,
			allocations_per_axis: 4,
			max_candidates: 9,
			max_path_vertices: 9,
			min_grade: 0.0007,
			lake_radius: 2_500.0,
			correction_reserve: 600.0,
			closed_lake_fraction: 0.25,
		}
	}
}

impl BasinPlanningConfig {
	pub fn allocation_size(&self) -> f32 {
		self.allocation_size.max(4_096.0)
	}
	pub fn allocations_per_axis(&self) -> u32 {
		self.allocations_per_axis.clamp(2, 8)
	}
	pub fn complex_size(&self) -> f32 {
		self.allocation_size() * self.allocations_per_axis() as f32
	}
}

impl BasinPlan {
	pub fn empty(bounds: Bounds2, seed: u32) -> Self {
		Self {
			seed,
			bounds,
			points: Vec::new(),
			reaches: Vec::new(),
			candidate_outlets: Vec::new(),
			features: Vec::new(),
			closed: true,
		}
	}

	/// Coordinate-derived keys remain canonical under negative coordinates,
	/// reversed discovery and eviction. Reserved low bits encode proposal slots.
	pub fn spatial_key(seed: u32, p: Vec2) -> u64 {
		let mut h = (u64::from(p.x.to_bits()) << 32) | u64::from(p.y.to_bits());
		h ^= u64::from(seed).wrapping_mul(0x9e3779b97f4a7c15);
		h = (h ^ (h >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
		h = (h ^ (h >> 27)).wrapping_mul(0x94d049bb133111eb);
		(h ^ (h >> 31)) & !0xff
	}

	/// Survey at most nine candidates, retaining a sink and two tributaries.
	pub fn propose(
		bounds: Bounds2,
		seed: u32,
		config: &BasinPlanningConfig,
		height: impl Fn(Vec2) -> f32,
	) -> Self {
		let mut plan = Self::empty(bounds, seed);
		if !config.enabled || config.max_candidates == 0 {
			return plan;
		}
		let center = (bounds.min + bounds.max) * 0.5;
		let size = bounds.max - bounds.min;
		let key = Self::spatial_key(seed, bounds.min);
		let unit = |shift: u32| ((key >> shift) & 0xffff) as f32 / 65535.0;
		let survey_center = center + Vec2::new(unit(16) - 0.5, unit(32) - 0.5) * size * 0.26;
		let mut candidates = Vec::new();
		for i in 0..config.max_candidates.min(9) {
			let p =
				survey_center + Vec2::new((i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0) * size * 0.08;
			let h = height(p);
			if h.is_finite() {
				candidates.push((h, i, p));
			}
		}
		candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
		let Some(&(h, _, sink)) = candidates.first() else {
			return plan;
		};
		let area = size.x * size.y / 3.0;
		let angle = unit(48) * std::f32::consts::TAU;
		for (i, p) in [
			sink,
			center + Vec2::from_angle(angle) * size * 0.25,
			center + Vec2::from_angle(angle + 2.3) * size * 0.25,
		]
		.into_iter()
		.enumerate()
		{
			let sampled = height(p);
			plan.points.push(BasinPoint {
				key: BasinPointKey(key | i as u64),
				position: p,
				surface: if sampled.is_finite() { sampled - 6.0 } else { h - 6.0 },
				radii: Vec2::ZERO,
				rotation: 0.0,
				depth: 8.0,
				contributing_area: area,
				lake_group: None,
			});
		}
		plan.candidate_outlets.push(plan.points[0].key);
		plan
	}

	/// Resolve only constituent proposals. The strict sink order is a DAG by
	/// construction; every connection is stored in this single reach table.
	pub fn resolve(
		bounds: Bounds2,
		seed: u32,
		proposals: &[Self],
		config: &BasinPlanningConfig,
		height: impl Fn(Vec2) -> f32,
	) -> Self {
		let mut result = Self::empty(bounds, seed);
		if !config.enabled {
			return result;
		}
		let mut proposals: Vec<_> = proposals.iter().filter(|p| !p.points.is_empty()).collect();
		proposals.sort_by_key(|p| p.points[0].key);
		if proposals.is_empty() {
			return result;
		}
		let center = (bounds.min + bounds.max) * 0.5;
		// A large lake must fit, including its shore/apron. Select among interior
		// sinks; small allocations deterministically reduce its size.
		let radius =
			config.lake_radius.max(1.0).min((bounds.max - bounds.min).min_element() * 0.06);
		let reserve = config.correction_reserve.max(600.0);
		let lake_margin = radius * 2.4 + reserve;
		let root = proposals
			.iter()
			.filter(|p| {
				let c = p.points[0].position;
				(c - bounds.min).min_element() > lake_margin
					&& (bounds.max - c).min_element() > lake_margin
			})
			.min_by(|a, b| {
				a.points[0]
					.surface
					.total_cmp(&b.points[0].surface)
					.then(a.points[0].key.cmp(&b.points[0].key))
			})
			.copied();
		let Some(root) = root else {
			return result;
		};
		let root_key = root.points[0].key;
		let lake_center = root.points[0].position;
		let body = Self::spatial_key(seed ^ 0xBA51_1691, bounds.min);
		let lake_key = body | 0xf0;
		let low = proposals
			.iter()
			.flat_map(|p| &p.points)
			.map(|p| p.surface)
			.fold(f32::INFINITY, f32::min)
			- 12.0;
		let closed_unit = ((body >> 40) as u32) as f32 / 16_777_215.0;
		result.closed = closed_unit < config.closed_lake_fraction.clamp(0.0, 1.0);
		for proposal in &proposals {
			result.points.extend(proposal.points.clone());
		}
		// Asymmetric rotated bays span ten kilometres, with a constricted middle
		// and hooked side arms rather than scaled pocket discs.
		for (i, offset, radii, rotation) in [
			(0, Vec2::ZERO, Vec2::new(0.9, 0.45), -0.2),
			(1, Vec2::new(-0.95, 0.15), Vec2::new(0.9, 0.65), 0.4),
			(2, Vec2::new(1.05, -0.2), Vec2::new(1.05, 0.60), -0.35),
			(3, Vec2::new(-1.6, 0.65), Vec2::new(0.55, 0.35), -0.4),
			(4, Vec2::new(0.95, 0.65), Vec2::new(0.38, 0.75), 0.55),
			(5, Vec2::new(-0.45, -0.58), Vec2::new(0.55, 0.35), 0.1),
			(6, Vec2::new(1.65, -0.65), Vec2::new(0.5, 0.4), 0.6),
		]
		.into_iter()
		{
			let key = if i == 0 { root_key } else { BasinPointKey(body | (0xf0 + i)) };
			if i == 0 {
				if let Some(p) = result.points.iter_mut().find(|p| p.key == key) {
					p.surface = low;
					p.radii = radii * radius;
					p.rotation = rotation;
					p.depth = 55.0;
					p.lake_group = Some(lake_key);
				}
			} else {
				result.points.push(BasinPoint {
					key,
					position: lake_center + offset * radius,
					surface: low,
					radii: radii * radius,
					rotation,
					depth: 65.0,
					contributing_area: 0.0,
					lake_group: Some(lake_key),
				});
			}
		}
		// Collapse every surveyed junction inundated by the lake before solving
		// directed levels. Such junctions are not additional bowl geometries.
		let bowls: Vec<_> = result
			.points
			.iter()
			.filter(|p| p.lake_group == Some(lake_key))
			.cloned()
			.collect();
		for p in &mut result.points {
			if p.radii == Vec2::ZERO
				&& bowls.iter().any(|b| {
					crate::Ellipse {
						center: b.position,
						radii: b.radii + Vec2::splat(244.0),
						rotation: b.rotation,
					}
					.radial_norm(p.position)
						<= 1.0
				}) {
				p.lake_group = Some(lake_key);
				p.surface = low;
			}
		}
		// Order sinks by increasing distance to the lake, then height and key.
		// Choosing only an earlier sink separates exploration from flow and
		// prevents even flat or adversarial height fixtures from cycling.
		let mut sinks: Vec<_> = proposals.iter().map(|p| p.points[0].clone()).collect();
		sinks.sort_by(|a, b| {
			a.position
				.distance_squared(lake_center)
				.total_cmp(&b.position.distance_squared(lake_center))
				.then(a.surface.total_cmp(&b.surface))
				.then(a.key.cmp(&b.key))
		});
		let mut edges = Vec::new();
		for (i, sink) in sinks.iter().enumerate() {
			if i > 0 {
				let target = sinks[..i].iter().min_by(|a, b| {
					a.position
						.distance_squared(sink.position)
						.total_cmp(&b.position.distance_squared(sink.position))
						.then(a.key.cmp(&b.key))
				});
				if let Some(target) = target {
					edges.push((sink.key, target.key));
				}
			}
			if let Some(proposal) = proposals.iter().find(|p| p.points[0].key == sink.key) {
				for head in proposal.points.iter().skip(1) {
					edges.push((head.key, sink.key));
				}
			}
		}
		for (from, to) in &mut edges {
			if result.points.iter().any(|p| p.key == *from && p.lake_group == Some(lake_key)) {
				*to = root_key;
			}
		}
		edges.retain(|(from, to)| from != to);
		// Optional spillway ends at an internal terminal sink. Worldwide routing
		// deliberately does not request neighboring resolved complexes.
		if !result.closed {
			let direction = (lake_center - center).normalize_or_zero();
			let direction = if direction.length_squared() < 0.5 { Vec2::Y } else { direction };
			let terminal = (lake_center + direction * radius * 3.5).clamp(
				bounds.min + Vec2::splat(reserve + 1000.0),
				bounds.max - Vec2::splat(reserve + 1000.0),
			);
			let terminal_key = BasinPointKey(body | 0xfe);
			result.points.push(BasinPoint {
				key: terminal_key,
				position: terminal,
				surface: low - lake_center.distance(terminal) * config.min_grade.max(0.0),
				radii: Vec2::splat(280.0),
				rotation: 0.0,
				depth: 15.0,
				contributing_area: 0.0,
				lake_group: Some(body | 0xfe),
			});
			edges.push((root_key, terminal_key));
			result.candidate_outlets.push(terminal_key);
		} else {
			result.candidate_outlets.push(root_key);
		}
		result.points.sort_by_key(|p| p.key);
		let lookup: BTreeMap<_, _> =
			result.points.iter().enumerate().map(|(i, p)| (p.key, i)).collect();
		edges.sort();
		for (from, to) in edges {
			let a = &result.points[lookup[&from]];
			let b = &result.points[lookup[&to]];
			let path = Self::route(a.position, b.position, bounds, config, &height);
			result.reaches.push(BasinReach {
				key: from.0,
				from,
				to,
				path,
				levels: Vec::new(),
				channel_half_width: 35.0,
				valley_half_width: 300.0,
				grade_falloff: 700.0,
				depth: 8.0,
				contributing_area: 0.0,
			});
		}
		result.solve(config);
		result.describe_features(body, reserve);
		result
	}

	fn route(
		a: Vec2,
		b: Vec2,
		bounds: Bounds2,
		config: &BasinPlanningConfig,
		height: &impl Fn(Vec2) -> f32,
	) -> Vec<Vec2> {
		let count = config.max_path_vertices.clamp(2, 17);
		let axis = b - a;
		let side = Vec2::new(-axis.y, axis.x).normalize_or_zero();
		let route_pad = (800.0_f32.min(config.allocation_size() * 0.06)
			+ 700.0_f32.min(config.allocation_size() * 0.08))
		.max(180.0_f32.min(config.allocation_size() * 0.02) + config.correction_reserve.max(600.0));
		let mut path = vec![a];
		for i in 1..count - 1 {
			let t = i as f32 / (count - 1) as f32;
			let p = a + axis * t;
			let bend = (axis.length() * 0.13).min(1000.0) * (std::f32::consts::PI * t).sin();
			let candidate = [p - side * bend, p, p + side * bend]
				.into_iter()
				.filter(|p| {
					(*p - bounds.min).min_element() >= route_pad
						&& (bounds.max - *p).min_element() >= route_pad
				})
				.min_by(|a, b| height(*a).total_cmp(&height(*b)))
				.unwrap_or(p);
			path.push(candidate);
		}
		path.push(b);
		path
	}

	fn solve(&mut self, config: &BasinPlanningConfig) {
		let index: BTreeMap<_, _> =
			self.points.iter().enumerate().map(|(i, p)| (p.key, i)).collect();
		// Kahn order, stable by canonical point index. Lake lobes are one level
		// before this solve and have no independent incoming/outgoing edges.
		let mut indegree = vec![0usize; self.points.len()];
		for r in &self.reaches {
			indegree[index[&r.to]] += 1;
		}
		let mut order = Vec::new();
		while let Some(i) =
			(0..self.points.len()).find(|&i| indegree[i] == 0 && !order.contains(&i))
		{
			order.push(i);
			for r in self.reaches.iter().filter(|r| r.from == self.points[i].key) {
				indegree[index[&r.to]] -= 1;
			}
		}
		for &i in order.iter().rev() {
			let point_key = self.points[i].key;
			for r in self.reaches.iter().filter(|r| r.from == point_key) {
				let j = index[&r.to];
				let length: f32 = r.path.windows(2).map(|p| p[0].distance(p[1])).sum();
				if self.points[i].lake_group.is_none() {
					self.points[i].surface = self.points[i]
						.surface
						.max(self.points[j].surface + length * config.min_grade.max(0.0));
				}
			}
		}
		for &i in &order {
			let point_key = self.points[i].key;
			for r in self.reaches.iter_mut().filter(|r| r.from == point_key) {
				let j = index[&r.to];
				r.contributing_area = self.points[i].contributing_area;
				self.points[j].contributing_area += r.contributing_area;
				r.channel_half_width = (18.0 + r.contributing_area.sqrt() * 0.006)
					.clamp(30.0, 180.0)
					.min(config.allocation_size() * 0.02);
				r.valley_half_width = (r.channel_half_width * 5.0).clamp(200.0, 800.0);
				r.valley_half_width = r.valley_half_width.min(config.allocation_size() * 0.06);
				r.grade_falloff = 700.0_f32.min(config.allocation_size() * 0.08);
				// Independently confined sections survive as gorges.
				if r.key % 3 == 0 {
					r.valley_half_width *= 0.35;
				}
				r.grade_between(&self.points[i], &self.points[j], &self.points);
			}
		}
	}

	fn describe_features(&mut self, body: u64, reserve: f32) {
		let mut lakes: BTreeMap<u64, Vec<BasinPointKey>> = BTreeMap::new();
		for p in &self.points {
			if let Some(group) = p.lake_group.filter(|_| p.radii.min_element() > 0.0) {
				lakes.entry(group).or_default().push(p.key);
			}
		}
		for (group, keys) in lakes {
			let mut min = Vec2::splat(f32::INFINITY);
			let mut max = Vec2::splat(f32::NEG_INFINITY);
			for p in self.points.iter().filter(|p| keys.contains(&p.key)) {
				let (a, b) =
					crate::Ellipse { center: p.position, radii: p.radii, rotation: p.rotation }
						.aabb();
				min = min.min(a - Vec2::splat(reserve));
				max = max.max(b + Vec2::splat(reserve));
			}
			self.features.push(BasinFeature {
				slot: self.features.len() as u32,
				body_key: group,
				kind: BasinFeatureKind::Lake,
				point_keys: keys,
				reach_keys: Vec::new(),
				max_effect_bounds: Bounds2 { min, max },
			});
		}
		for r in &self.reaches {
			let pad = (r.valley_half_width + r.grade_falloff).max(r.channel_half_width + reserve);
			let min = r.path.iter().copied().fold(Vec2::splat(f32::INFINITY), Vec2::min)
				- Vec2::splat(pad);
			let max = r.path.iter().copied().fold(Vec2::splat(f32::NEG_INFINITY), Vec2::max)
				+ Vec2::splat(pad);
			self.features.push(BasinFeature {
				slot: self.features.len() as u32,
				body_key: body,
				kind: BasinFeatureKind::River,
				point_keys: Vec::new(),
				reach_keys: vec![r.key],
				max_effect_bounds: Bounds2 { min, max },
			});
		}
	}

	/// Cheap diagnostics can validate a whole graph without realizing terrain.
	pub fn is_valid(&self) -> bool {
		let index: BTreeMap<_, _> =
			self.points.iter().enumerate().map(|(i, p)| (p.key, i)).collect();
		if index.len() != self.points.len()
			|| self.points.iter().any(|p| !p.surface.is_finite() || !p.position.is_finite())
		{
			return false;
		}
		let mut indegree = vec![0usize; self.points.len()];
		for r in &self.reaches {
			let (Some(&from), Some(&to)) = (index.get(&r.from), index.get(&r.to)) else {
				return false;
			};
			if from == to {
				return false;
			}
			indegree[to] += 1;
		}
		let mut visited = vec![false; self.points.len()];
		while let Some(i) = (0..visited.len()).find(|&i| !visited[i] && indegree[i] == 0) {
			visited[i] = true;
			for r in self.reaches.iter().filter(|r| r.from == self.points[i].key) {
				indegree[index[&r.to]] -= 1;
			}
		}
		visited.iter().all(|&v| v)
			&& self.features.iter().all(|f| {
				self.bounds.contains(f.max_effect_bounds.min)
					&& self.bounds.contains(f.max_effect_bounds.max)
			}) && self.reaches.iter().all(|r| {
			r.path.len() == r.levels.len() && r.levels.windows(2).all(|p| p[0] >= p[1] - 0.001)
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	fn fixture(seed: u32, closed: bool) -> BasinPlan {
		let config = BasinPlanningConfig {
			closed_lake_fraction: if closed { 1.0 } else { 0.0 },
			..Default::default()
		};
		let bounds = Bounds2::from_xz(-20_480.0, -20_480.0, 20_480.0, 20_480.0);
		let height = |p: Vec2| 500.0 + p.y * 0.004 + (p.x * 0.0002).sin() * 80.0;
		let mut proposals = Vec::new();
		for x in 0..4 {
			for z in 0..4 {
				let min = bounds.min + Vec2::new(x as f32, z as f32) * 10_240.0;
				proposals.push(BasinPlan::propose(
					Bounds2 { min, max: min + Vec2::splat(10_240.0) },
					seed,
					&config,
					height,
				));
			}
		}
		BasinPlan::resolve(bounds, seed, &proposals, &config, height)
	}
	#[test]
	fn connected_graph_has_downhill_reaches_and_contained_effects() {
		let plan = fixture(127, false);
		assert!(plan.is_valid());
		assert!(!plan.closed);
		assert!(plan.features.len() > 20);
		assert!(plan
			.points
			.iter()
			.any(|p| p.lake_group.is_some() && p.contributing_area > 100_000_000.0));
		for r in &plan.reaches {
			let from = plan.points.iter().find(|p| p.key == r.from);
			let to = plan.points.iter().find(|p| p.key == r.to);
			assert_eq!(r.levels.first().copied(), from.map(|p| p.surface));
			assert!(r.levels.last().zip(to).is_some_and(|(l, p)| (l - p.surface).abs() < 0.001));
		}
	}
	#[test]
	fn closed_lake_has_one_level_and_explicit_empty_proposals() {
		let plan = fixture(312, true);
		assert!(plan.closed);
		assert!(plan.is_valid());
		let lake: Vec<_> = plan
			.points
			.iter()
			.filter(|p| p.lake_group.is_some() && p.radii.min_element() > 0.0)
			.collect();
		assert_eq!(lake.len(), 7);
		assert!(lake.iter().all(|p| p.surface == lake[0].surface));
		let config = BasinPlanningConfig { enabled: false, ..Default::default() };
		assert!(BasinPlan::propose(plan.bounds, 0, &config, |_| 0.0).points.is_empty());
	}
	#[test]
	fn reversed_discovery_and_infeasible_outlets_are_deterministic() {
		let config = BasinPlanningConfig::default();
		let bounds = Bounds2::from_xz(-40_960.0, 0.0, 0.0, 40_960.0);
		let mut proposals = Vec::new();
		for x in 0..4 {
			for y in 0..4 {
				let min = bounds.min + Vec2::new(x as f32, y as f32) * 10_240.0;
				proposals.push(BasinPlan::propose(
					Bounds2 { min, max: min + Vec2::splat(10_240.0) },
					7,
					&config,
					|_| 100.0,
				));
			}
		}
		let a = BasinPlan::resolve(bounds, 7, &proposals, &config, |_| 100.0);
		proposals.reverse();
		let b = BasinPlan::resolve(bounds, 7, &proposals, &config, |_| 100.0);
		assert!(a.is_valid());
		assert_eq!(format!("{a:?}"), format!("{b:?}"));
		assert!(BasinPlan::resolve(bounds, 7, &[], &config, |_| f32::NAN).points.is_empty());
	}

	#[test]
	fn lake_mouth_vertices_share_the_hydraulic_level() {
		let plan = fixture(71, false);
		assert!(plan.is_valid());
		for reach in &plan.reaches {
			let to = plan.points.iter().find(|p| p.key == reach.to);
			let Some(target) = to.filter(|p| p.lake_group.is_some()) else {
				continue;
			};
			let group = target.lake_group;
			for (&p, &level) in reach.path.iter().zip(&reach.levels) {
				if plan
					.points
					.iter()
					.filter(|p| p.lake_group == group && p.radii.min_element() > 0.0)
					.any(|b| {
						crate::Ellipse { center: b.position, radii: b.radii, rotation: b.rotation }
							.radial_norm(p) < 1.0
					}) {
					assert!((level - target.surface).abs() < 0.001);
				}
			}
		}
	}
}
