//! Bounded, immutable drainage proposals and their canonical resolved graph.
//!
//! The planner samples only its supplied regional evaluator. Growth keys and
//! flow direction are independent: proposals survey local sinks; the owning
//! complex joins them, then solves shared levels and accumulated catchment.

pub mod corridors;
pub mod falls;
mod floodplain;
mod hierarchy;
mod island;
mod junctions;
mod lake;
mod network;
pub mod routing;

pub use lake::{BasinBedFeature, BasinLakeGrade};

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
	/// Sediment supply per unit runoff after upstream trapping, in [0,1].
	pub sediment: f32,
	pub key: u64,
	pub from: BasinPointKey,
	pub to: BasinPointKey,
	/// Final wet centerline, including channel bends and lake-mouth cuts.
	pub path: Vec<Vec2>,
	pub levels: Vec<f32>,
	/// Surveyed channel ground, including the receiving valley cut at confluences.
	pub terrain_reference: Vec<f32>,
	/// Broad valley axis and its aligned hydraulic and native-ground profiles.
	/// Terrain grading follows this axis independently of the wet centerline.
	pub valley_path: Vec<Vec2>,
	pub valley_levels: Vec<f32>,
	pub valley_reference: Vec<f32>,
	pub channel_bends: Vec<routing::ChannelBend>,
	pub channel_half_width: f32,
	pub valley_half_width: f32,
	/// Dry floodplain datum above the hydraulic water level.
	pub valley_floor_clearance: f32,
	pub valley_side_slope: f32,
	/// One pair of surveyed shoulders per valley station, bounded by valley_half_width.
	pub valley_sections: Vec<terrain_stamps::PolylineCrossSection>,
	pub grade_falloff: f32,
	pub depth: f32,
	pub contributing_area: f32,
}

impl BasinReach {
	fn proposed(from: BasinPointKey, to: BasinPointKey, path: Vec<Vec2>) -> Self {
		Self {
			key: from.0,
			sediment: 0.0,
			from,
			to,
			path,
			levels: Vec::new(),
			terrain_reference: Vec::new(),
			valley_path: Vec::new(),
			valley_levels: Vec::new(),
			valley_reference: Vec::new(),
			channel_bends: Vec::new(),
			channel_half_width: 35.0,
			valley_half_width: 300.0,
			valley_floor_clearance: 12.0,
			valley_side_slope: 0.2,
			valley_sections: Vec::new(),
			grade_falloff: 700.0,
			depth: 8.0,
			contributing_area: 0.0,
		}
	}

	/// Convert accumulated drainage area into a bankfull radius. The smallest
	/// surveyed spring already represents tens of square kilometres, so it
	/// gets a lower runoff coefficient than a developed tributary. The
	/// reservation remains a hard upper bound at every scale.
	fn size_channel(&mut self, config: &BasinPlanningConfig, grade: f32, scale: f32) {
		const SOURCE_YIELD: f32 = 0.24;
		const MATURE_LENGTH_KM: f32 = 16.0;
		const RADIUS_PER_KM: f32 = 2.5;
		const CONFINED_GRADE: f32 = 0.05;
		const MAX_CONTRACTION: f32 = 0.24;
		const MIN_RADIUS_M: f32 = 3.5;
		const MIN_DEPTH_M: f32 = 3.5;
		const DEPTH_RATIO: f32 = 0.32;
		const MIN_BANK_M: f32 = 1.5;
		const BANK_RATIO: f32 = 0.14;
		let length_km = self.contributing_area.max(0.0).sqrt() / 1000.0;
		let maturity = procedural_common::Smoothstep01::eval(length_km / MATURE_LENGTH_KM);
		let yield_factor = SOURCE_YIELD + (1.0 - SOURCE_YIELD) * maturity;
		let confinement = procedural_common::Smoothstep01::eval(grade / CONFINED_GRADE);
		let radius =
			RADIUS_PER_KM * length_km * yield_factor * (1.0 - MAX_CONTRACTION * confinement);
		self.channel_half_width =
			radius.max(MIN_RADIUS_M).min(BasinPlan::width_cap(config) * scale);
		self.depth = (self.depth * scale.sqrt())
			.min((self.channel_half_width * DEPTH_RATIO).max(MIN_DEPTH_M));
		self.valley_floor_clearance = (self.valley_floor_clearance * scale)
			.min((self.channel_half_width * BANK_RATIO).max(MIN_BANK_M));
	}

	fn lake_interval(
		path: &[Vec2],
		width: f32,
		group: u64,
		points: &[BasinPoint],
	) -> Option<(f32, f32)> {
		let mut entry = f32::INFINITY;
		let mut exit = f32::NEG_INFINITY;
		let mut prefix = 0.0;
		for segment in path.windows(2) {
			let axis = segment[1] - segment[0];
			let segment_length = axis.length();
			for point in points
				.iter()
				.filter(|p| p.lake_group == Some(group) && p.radii.min_element() > 0.0)
			{
				let radii = point.radii + Vec2::splat(width + lake::MOUTH_PAD);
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
	}

	/// Split at the hydraulic union's mouth and hold its exact level while
	/// inside the lake. A graded segment must not slope across a flat lobe.
	fn grade_between(
		&mut self,
		from: &BasinPoint,
		to: &BasinPoint,
		points: &[BasinPoint],
		survey_path: &[Vec2],
		survey_heights: &[f32],
		minimum_grade: f32,
	) {
		let length: f32 = self.path.windows(2).map(|p| p[0].distance(p[1])).sum();
		let interval = |group: Option<u64>| {
			Self::lake_interval(&self.path, self.channel_half_width, group?, points)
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
		self.terrain_reference = self
			.path
			.iter()
			.map(|&p| terrain_stamps::grade_along_polyline(survey_path, survey_heights, p, 0.0))
			.collect();
		self.solve_profile(from, to, start, end, minimum_grade);
	}

	fn solve_profile(
		&mut self,
		from: &BasinPoint,
		to: &BasinPoint,
		start: f32,
		end: f32,
		minimum_grade: f32,
	) {
		let mut distance = 0.0;
		let mut previous_active = 0.0;
		let mut previous_level = from.surface;
		let active_length = (end - start).max(0.001);
		let slope = minimum_grade
			.max(0.0)
			.min(((from.surface - to.surface) / active_length).max(0.0));
		self.levels = self
			.path
			.iter()
			.enumerate()
			.map(|(k, _)| {
				if k > 0 {
					distance += self.path[k - 1].distance(self.path[k]);
				}
				let active = (distance - start).clamp(0.0, active_length);
				let floor = (to.surface + slope * (active_length - active)).min(previous_level);
				let ceiling =
					(previous_level - slope * (active - previous_active).max(0.0)).max(floor);
				let level = if k + 1 == self.path.len() {
					to.surface
				} else if distance <= start + 0.001 {
					from.surface
				} else if distance >= end - 0.001 {
					to.surface
				} else {
					(self.terrain_reference[k] - self.depth * 0.75).clamp(floor, ceiling)
				};
				previous_level = level;
				previous_active = active;
				level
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
	/// Shared vertical datum for the overlapping hydraulic nodes.
	pub lake_grade: Option<BasinLakeGrade>,
}

#[derive(Debug, Clone)]
pub struct BasinPlan {
	pub seed: u32,
	pub bounds: Bounds2,
	pub points: Vec<BasinPoint>,
	pub reaches: Vec<BasinReach>,
	pub candidate_outlets: Vec<BasinPointKey>,
	pub features: Vec<BasinFeature>,
	pub falls: Vec<falls::Waterfall>,
	pub closed: bool,
}

/// Explicit survey and vertex limits; planning never requests fine terrain.
#[derive(Debug, Clone)]
pub struct BasinPlanningConfig {
	pub enabled: bool,
	/// Group adjoining regions and select receiving lake sizes from the world seed.
	pub hierarchical: bool,
	pub allocation_size: f32,
	pub allocations_per_axis: u32,
	pub max_candidates: usize,
	/// Hard limit on channel stations, excluding lake-mouth splits.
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
			hierarchical: true,
			allocation_size: 10_240.0,
			allocations_per_axis: 4,
			max_candidates: 9,
			max_path_vertices: Self::MAX_CHANNEL_VERTICES,
			min_grade: 0.0007,
			lake_radius: 2_500.0,
			correction_reserve: Self::MIN_CORRECTION_RESERVE,
			closed_lake_fraction: 0.25,
		}
	}
}

impl BasinPlanningConfig {
	/// The whole warped lake apron must fit, including the ellipse SDF aspect factor.
	pub const MIN_CORRECTION_RESERVE: f32 = 600.0;
	const MAX_CHANNEL_HALF_WIDTH: f32 = 180.0;

	// Keep the original survey and primary-bend resolution independent of
	// extra stations needed between bends on long rivers.
	const MAX_CHANNEL_VERTICES: usize = 320;
	const REGIONAL_CHANNEL_VERTICES: usize = 192;
	fn survey_budget(&self) -> usize {
		const MAX_SURVEY_VERTICES: usize = 96;
		self.max_path_vertices.clamp(2, MAX_SURVEY_VERTICES)
	}

	fn reserve(&self) -> f32 {
		self.correction_reserve.max(Self::MIN_CORRECTION_RESERVE)
	}

	fn route_margin(&self) -> f32 {
		self.reserve() + Self::MAX_CHANNEL_HALF_WIDTH
	}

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
			falls: Vec::new(),
			closed: true,
		}
	}

	/// Shared by the solved graph, its realized channels, and their side waters.
	pub fn hydraulic_body_key(&self) -> u64 {
		const DRAINAGE_SALT: u32 = 0xBA51_1691;
		Self::spatial_key(self.seed ^ DRAINAGE_SALT, self.bounds.min)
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

	/// Survey at most nine candidates, retaining a sink and one to three tributaries.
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
		// More relief offers more headwater gullies. Keep the total
		// contributing area fixed as the local number of springs changes.
		let relief = candidates.last().map_or(0.0, |v| v.0 - h);
		let springs = if relief < 22.0 {
			1
		} else if relief > 420.0 && unit(8) < 0.6 {
			3
		} else {
			2
		};
		let area = size.x * size.y / (springs + 1) as f32;
		let angle = unit(48) * std::f32::consts::TAU;
		for i in 0..=springs {
			let p = if i == 0 {
				sink
			} else {
				let bearing = angle + [0.0, 2.3, 4.35][i - 1];
				center + Vec2::from_angle(bearing) * size * 0.25
			};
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
		let surveyed = Self::catchments(bounds, proposals, config);
		let mut proposals: Vec<_> = surveyed.iter().filter(|p| !p.points.is_empty()).collect();
		proposals.sort_by_key(|p| p.points[0].key);
		if proposals.is_empty() {
			return result;
		}
		let center = (bounds.min + bounds.max) * 0.5;
		// A large lake must fit, including its shore/apron. Select among interior
		// sinks; small allocations deterministically reduce its size.
		const OWNER_MARGIN_RADII: f32 = 4.1;
		const LAKE_DRAWDOWN: f32 = 12.0;
		let radius = config.receiving_radius(&result);
		let has_lake = radius > 0.0;
		let reserve = config.reserve();
		let spillway = BasinLakeGrade::spillway_distance(radius);
		let lake_margin = if has_lake {
			(radius * OWNER_MARGIN_RADII).max(spillway + lake::TERMINAL_RADIUS) + reserve
		} else {
			config.route_margin()
		};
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
		let body = result.hydraulic_body_key();
		let lake_key = body | lake::GROUP_SLOT;
		let low = proposals
			.iter()
			.flat_map(|p| &p.points)
			.map(|p| p.surface)
			.fold(f32::INFINITY, f32::min)
			- LAKE_DRAWDOWN;
		// Use the most significant bits that fit exactly in an f32.
		const SHIFT: u32 = u64::BITS - f32::MANTISSA_DIGITS;
		let closed_unit = (body >> SHIFT) as f32 / (u64::MAX >> SHIFT) as f32;
		result.closed = !has_lake || closed_unit < config.closed_lake_fraction.clamp(0.0, 1.0);
		for proposal in &proposals {
			result.points.extend(proposal.points.clone());
		}
		let lake_grade = if has_lake {
			let Some(grade) = result.survey_lake(root_key, lake_key, low, radius, &height) else {
				return Self::empty(bounds, seed);
			};
			Some(grade)
		} else {
			None
		};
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
						radii: b.radii + Vec2::splat(Self::width_cap(config) + lake::MOUTH_PAD),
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
		let mut sinks: Vec<_> = proposals
			.iter()
			.filter_map(|p| {
				result.points.iter().find(|resolved| resolved.key == p.points[0].key).cloned()
			})
			.collect();
		sinks.sort_by(|a, b| {
			a.position
				.distance_squared(lake_center)
				.total_cmp(&b.position.distance_squared(lake_center))
				.then(a.surface.total_cmp(&b.surface))
				.then(a.key.cmp(&b.key))
		});
		let regional =
			config.hierarchical && (bounds.max - bounds.min).min_element() > config.complex_size();
		let mut edges = if regional {
			Self::connect_regions(&sinks, bounds, config, &height)
		} else {
			Vec::new()
		};
		let mut accepted = Vec::new();
		for (i, sink) in sinks.iter().enumerate() {
			if !regional && i > 0 {
				// A nearby sink behind a high divide can be a worse outlet than
				// a slightly longer low corridor. Survey each candidate once; the
				// strict predecessor order still guarantees an acyclic graph.
				let target = sinks[..i]
					.iter()
					.filter(|target| target.surface <= sink.surface)
					.map(|target| (Self::outlet_cost(sink, target, &accepted, &height), target))
					.min_by(|(a, pa), (b, pb)| a.total_cmp(b).then(pa.key.cmp(&pb.key)))
					.map(|(_, point)| point);
				if let Some(target) = target {
					edges.push((sink.key, target.key));
					accepted.push((sink, target));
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
			let terminal = lake_center + direction * spillway;
			let terminal_key = BasinPointKey(body | lake::TERMINAL_SLOT);
			result.points.push(BasinPoint {
				key: terminal_key,
				position: terminal,
				surface: low - lake_center.distance(terminal) * config.min_grade.max(0.0),
				radii: Vec2::splat(lake::TERMINAL_RADIUS),
				rotation: 0.0,
				depth: lake::TERMINAL_DEPTH,
				contributing_area: 0.0,
				lake_group: Some(terminal_key.0),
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
			result.reaches.push(BasinReach::proposed(from, to, path));
		}
		result.align_junctions(config, lake_grade.as_ref(), lake_key, low, &height);
		// Reject malformed proposal graphs as a unit, never publish a
		// partially connected complex after a missing node or cycle.
		if result.reserve_network(config, &height).is_none() {
			return Self::empty(bounds, seed);
		}
		let mut grades = result.solve(config, &height);
		if let Some(grade) = lake_grade {
			grades.insert(lake_key, grade);
		}
		for (&group, grade) in &mut grades {
			if let Some(point) = result.points.iter().find(|p| p.lake_group == Some(group)) {
				result.author_lake_bed(grade, group, point.surface, &height);
				if config.hierarchical {
					result.survey_islands(grade, group, point.surface, config, &height);
				}
			}
		}
		result.describe_features(body, reserve, grades);
		result
	}

	fn route(
		a: Vec2,
		b: Vec2,
		bounds: Bounds2,
		config: &BasinPlanningConfig,
		height: &impl Fn(Vec2) -> f32,
	) -> Vec<Vec2> {
		routing::ValleyRoute::survey(a, b, bounds, config, height)
	}

	/// Remove redundant smoothing vertices before hydraulic mouth insertion.
	/// Every discarded vertex lies within `tolerance` of its replacement chord;
	/// convexity of distance to a segment gives the same bound between vertices.
	/// Chords remain inside the original convex hull and endpoints never move.
	/// When supplied, surveyed heights must also fit the replacement profile
	/// within this tolerance; XZ collinearity alone cannot discard relief.
	fn simplify_route(path: &[Vec2], tolerance: f32, heights: Option<&[f32]>) -> Vec<Vec2> {
		if path.len() <= 2 {
			return path.to_vec();
		}
		let mut keep = vec![false; path.len()];
		keep[0] = true;
		keep[path.len() - 1] = true;
		let mut pending = vec![(0, path.len() - 1)];
		while let Some((first, last)) = pending.pop() {
			let axis = path[last] - path[first];
			let mut farthest = None;
			let mut max_distance_squared = tolerance.max(0.0).powi(2);
			for i in first + 1..last {
				let t = ((path[i] - path[first]).dot(axis) / axis.length_squared().max(1e-12))
					.clamp(0.0, 1.0);
				let mut distance_squared = path[i].distance_squared(path[first] + axis * t);
				if let Some(h) = heights {
					// A straight XZ route may still cross a sharp crest shoulder.
					// Preserve its sampled profile to the same metre-scale bound.
					let vertical_error = h[i] - (h[first] + (h[last] - h[first]) * t);
					distance_squared = distance_squared.max(vertical_error * vertical_error);
				}
				if distance_squared > max_distance_squared {
					max_distance_squared = distance_squared;
					farthest = Some(i);
				}
			}
			if let Some(i) = farthest {
				keep[i] = true;
				pending.push((i, last));
				pending.push((first, i));
			}
		}
		path.iter().zip(keep).filter_map(|(&p, retain)| retain.then_some(p)).collect()
	}

	/// Steep headwaters erode fresh material, low gradients deposit part
	/// of the incoming load, and lakes trap most sediment at the inlet.
	fn sediment_supply(incoming: f32, local: f32, total: f32, slope: f32, from_lake: bool) -> f32 {
		const EROSIVE_GRADE: f32 = 0.035;
		const BACKGROUND_YIELD: f32 = 0.30;
		const FLOODPLAIN_TRAPPING: f32 = 0.22;
		const LAKE_TRAPPING: f32 = 0.86;
		let energy = (slope / EROSIVE_GRADE).clamp(0.0, 1.0);
		let eroded = local * (BACKGROUND_YIELD + (1.0 - BACKGROUND_YIELD) * energy);
		let trapped = if from_lake { LAKE_TRAPPING } else { FLOODPLAIN_TRAPPING * (1.0 - energy) };
		((eroded + incoming * (1.0 - trapped)) / total.max(1.0)).clamp(0.0, 1.0)
	}

	fn solve(
		&mut self,
		config: &BasinPlanningConfig,
		height: &impl Fn(Vec2) -> f32,
	) -> BTreeMap<u64, BasinLakeGrade> {
		self.solve_channels(config, height, 1.0)
	}

	/// Scale the minimum channel dimensions for short island catchments.
	/// Accumulation, grade, channel fitting and confluence rules stay shared.
	fn solve_channels(
		&mut self,
		config: &BasinPlanningConfig,
		height: &impl Fn(Vec2) -> f32,
		scale: f32,
	) -> BTreeMap<u64, BasinLakeGrade> {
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
		self.fit_drainage(&order, &index, config.min_grade.max(0.0), height);
		for &i in order.iter().rev() {
			let point_key = self.points[i].key;
			for r in self.reaches.iter().filter(|r| r.from == point_key) {
				let j = index[&r.to];
				let length: f32 = r.path.windows(2).map(|p| p[0].distance(p[1])).sum();
				if self.points[i].lake_group.is_none() {
					// Reserve a gentle fall to the outlet if the target
					// gradient would lift the upstream catchment out of its valley.
					const LOWLAND_GRADE: f32 = 0.0001;
					let grade = config.min_grade.clamp(0.0, LOWLAND_GRADE);
					self.points[i].surface =
						self.points[i].surface.max(self.points[j].surface + length * grade);
				}
			}
		}
		self.fit_spillway_junctions(&index);
		let lakes = self.tributary_lakes(config, height);
		// Carry sediment in drainage-area units so tributaries mix by
		// discharge. Only native catchment contributes fresh sediment.
		let mut load = vec![0.0f32; self.points.len()];
		let rainfall: Vec<_> = self.points.iter().map(|p| p.contributing_area).collect();
		let mut projections = BTreeMap::new();
		let mut reserved: BTreeMap<_, _> = self
			.reaches
			.iter()
			.map(|r| {
				(r.from, network::Corridor::new(r, &r.path, Self::width_cap(config), &self.points))
			})
			.collect();
		for &i in &order {
			let point_key = self.points[i].key;
			for r in self.reaches.iter_mut().filter(|r| r.from == point_key) {
				let j = index[&r.to];
				r.contributing_area = self.points[i].contributing_area;
				let length: f32 = r.path.windows(2).map(|p| p[0].distance(p[1])).sum();
				let slope = (self.points[i].surface - self.points[j].surface) / length.max(1.0);
				r.sediment = Self::sediment_supply(
					load[i],
					rainfall[i],
					r.contributing_area,
					slope,
					self.points[i].lake_group.is_some(),
				);
				load[j] += r.contributing_area * r.sediment;
				self.points[j].contributing_area += r.contributing_area;
				r.size_channel(config, slope, scale);
				if config.survey_budget() > 2 {
					r.split_unsupported_chord(&self.points[i], &self.points[j], height);
				}
				let original_path = r.path.clone();
				let terrain: Vec<_> = original_path.iter().map(|&p| height(p)).collect();
				let relief = terrain
					.iter()
					.enumerate()
					.map(|(k, &h)| {
						let t = k as f32 / (terrain.len() - 1).max(1) as f32;
						(h - (self.points[i].surface
							+ (self.points[j].surface - self.points[i].surface) * t))
							.max(0.0)
					})
					.fold(0.0, f32::max);
				let available = r
					.path
					.iter()
					.map(|p| {
						(*p - self.bounds.min)
							.min_element()
							.min((self.bounds.max - *p).min_element())
					})
					.fold(f32::INFINITY, f32::min)
					- 1.0;
				// Maximum support is still reserved once for the complete reach.
				// Local floor width / confinement is surveyed after the grade solve.
				r.reserve_valley(available, relief, config.allocation_size());
				r.grade_falloff *= scale;
				// Measure shoulders on the original smooth route: simplifying a long
				// straight span must not remove its intermediate relief samples.
				let simple = Self::simplify_route(&r.path, 0.99, Some(&terrain));
				if network::Corridor::new(r, &simple, r.channel_half_width, &self.points)
					.fits(reserved.values())
				{
					r.path = simple;
				}
				r.grade_between(
					&self.points[i],
					&self.points[j],
					&self.points,
					&original_path,
					&terrain,
					config.min_grade,
				);
				r.valley_path = r.path.clone();
				r.valley_levels = r.levels.clone();
				r.valley_reference = r.terrain_reference.clone();
				r.survey_floodplain(height);
				let valley = routing::ValleyRoute::from_profile(
					r.valley_path.clone(),
					r.valley_levels.clone(),
					r.valley_reference.clone(),
				);
				let grading = r.survey_grading();
				let field = |p| {
					// Lake interiors retain their existing neck and residual
					// terrain. Reject local bends there rather than moving
					// a narrow carve through an island at a flat water datum.
					let inside_lake = self.points.iter().any(|point| {
						point.radii.min_element() > 0.0
							&& point.lake_group.is_some()
							&& crate::Ellipse {
								center: point.position,
								radii: point.radii
									+ Vec2::splat(r.channel_half_width + lake::MOUTH_PAD),
								rotation: point.rotation,
							}
							.radial_norm(p) <= 1.0
					});
					if inside_lake {
						f32::INFINITY
					} else {
						grading.modify_elevation(height(p), p.x, p.y)
					}
				};
				let channel_budget =
					config.max_path_vertices.clamp(2, BasinPlanningConfig::MAX_CHANNEL_VERTICES);
				let budget = config.survey_budget().max(valley.path.len());
				let fits = |c: &routing::ChannelRoute| {
					let pad = Vec2::splat(config.reserve() + r.channel_half_width);
					c.path
						.iter()
						.all(|&p| self.bounds.contains(p - pad) && self.bounds.contains(p + pad))
						&& network::Corridor::new(r, &c.path, r.channel_half_width, &self.points)
							.fits(reserved.values())
				};
				let mut channel = routing::ChannelRoute::build(
					&valley,
					self.bounds,
					r.channel_half_width,
					config.reserve(),
					r.key,
					budget,
					field,
				);
				if !channel.bends.is_empty() && !fits(&channel) {
					channel = routing::ChannelRoute {
						path: valley.path.clone(),
						distances: valley.distances.clone(),
						bends: Vec::new(),
					};
				}
				// Test the smaller deflections separately. A crowded junction
				// must not discard an otherwise valid set of broad bends.
				if let Some(refined) = channel
					.follow_banks(
						&valley,
						r.channel_half_width,
						r.key,
						channel_budget.min(BasinPlanningConfig::REGIONAL_CHANNEL_VERTICES),
						field,
					)
					.filter(fits)
				{
					channel = refined;
				}
				// Resolve the wet channel inside the older valley. Child stations
				// participate in the same corridor checks, mouth cuts and grade
				// solve as the parent route, before emitting any hydraulic nodes.
				if let Some(local) = channel
					.local_channel(&valley, r.channel_half_width, r.key, channel_budget, field)
					.filter(fits)
				{
					channel = local;
				}
				if channel.path != valley.path {
					let survey_path = channel.path.clone();
					let reference: Vec<_> = channel
						.distances
						.iter()
						.zip(&survey_path)
						.map(|(&s, &p)| valley.sample(&valley.reference, s).min(height(p)))
						.collect();
					r.path = channel.path;
					r.channel_bends = channel.bends;
					r.grade_between(
						&self.points[i],
						&self.points[j],
						&self.points,
						&survey_path,
						&reference,
						config.min_grade,
					);
					// Project hydraulic grades by the monotone valley parameter,
					// not nearest XZ across adjacent bends. Mouth cuts add only
					// two vertices and retain the same parameter ordering.
					let distances: Vec<_> = r
						.path
						.iter()
						.map(|&p| {
							terrain_stamps::grade_along_polyline(
								&survey_path,
								&channel.distances,
								p,
								0.0,
							)
						})
						.collect();
					projections.insert(
						r.key,
						junctions::ValleyProjection {
							valley: valley.distances,
							channel: distances,
						},
					);
				}
				reserved.insert(
					r.from,
					network::Corridor::new(r, &r.path, r.channel_half_width, &self.points),
				);
			}
		}
		self.finish_profiles(&index, &projections, config.min_grade, height);
		self.points.sort_by_key(|p| p.key);
		lakes
	}

	fn describe_features(
		&mut self,
		body: u64,
		reserve: f32,
		mut grades: BTreeMap<u64, BasinLakeGrade>,
	) {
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
			let grade = grades.remove(&group);
			for bed in grade.iter().flat_map(|g| &g.bed_features) {
				let bounds = bed.bounds();
				min = min.min(bounds.min);
				max = max.max(bounds.max);
			}
			self.features.push(BasinFeature {
				lake_grade: grade,
				slot: self.features.len() as u32,
				body_key: group,
				kind: BasinFeatureKind::Lake,
				point_keys: keys,
				reach_keys: Vec::new(),
				max_effect_bounds: Bounds2 { min, max },
			});
		}
		self.author_falls();
		for r in &self.reaches {
			let valley_pad = Vec2::splat(r.valley_half_width + r.grade_falloff);
			let channel_pad = Vec2::splat(r.channel_half_width + reserve);
			let mut min =
				(r.valley_path.iter().copied().fold(Vec2::splat(f32::INFINITY), Vec2::min)
					- valley_pad)
					.min(
						r.path.iter().copied().fold(Vec2::splat(f32::INFINITY), Vec2::min)
							- channel_pad,
					);
			let mut max =
				(r.valley_path.iter().copied().fold(Vec2::splat(f32::NEG_INFINITY), Vec2::max)
					+ valley_pad)
					.max(
						r.path.iter().copied().fold(Vec2::splat(f32::NEG_INFINITY), Vec2::max)
							+ channel_pad,
					);
			for fall in self.falls.iter().filter(|f| f.reach_key == r.key) {
				let b = fall.bounds();
				min = min.min(b.min);
				max = max.max(b.max);
			}
			self.features.push(BasinFeature {
				lake_grade: None,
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
		let mut outgoing = vec![false; self.points.len()];
		for r in &self.reaches {
			let (Some(&from), Some(&to)) = (index.get(&r.from), index.get(&r.to)) else {
				return false;
			};
			if from == to
				|| outgoing[from]
				|| r.key != r.from.0
				|| !r.channel_half_width.is_finite()
				|| r.channel_half_width <= 0.0
			{
				return false;
			}
			outgoing[from] = true;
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
			&& self.corridors_valid()
			&& self.features.iter().all(|f| {
				self.bounds.contains(f.max_effect_bounds.min)
					&& self.bounds.contains(f.max_effect_bounds.max)
			}) && self.reaches.iter().all(|r| {
			[
				(&r.path, &r.levels, &r.terrain_reference),
				(&r.valley_path, &r.valley_levels, &r.valley_reference),
			]
			.into_iter()
			.all(|(path, levels, reference)| {
				path.len() >= 2
					&& path.len() == levels.len()
					&& path.len() == reference.len()
					&& path.iter().all(|p| p.is_finite())
					&& levels.iter().chain(reference).all(|h| h.is_finite())
					&& path.first() == Some(&self.points[index[&r.from]].position)
					&& path.last() == Some(&self.points[index[&r.to]].position)
					&& levels.first() == Some(&self.points[index[&r.from]].surface)
					&& levels.last() == Some(&self.points[index[&r.to]].surface)
					&& levels.windows(2).all(|p| p[0] >= p[1])
			})
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	fn fixture(seed: u32, closed: bool) -> BasinPlan {
		let config = BasinPlanningConfig {
			hierarchical: false,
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
	fn creek_and_trunk_cross_sections_follow_catchment_and_grade() {
		let config = BasinPlanningConfig::default();
		let reach = |area_km2: f32, grade: f32| {
			let mut r = BasinReach::proposed(BasinPointKey(1), BasinPointKey(2), Vec::new());
			r.contributing_area = area_km2 * 1.0e6;
			r.size_channel(&config, grade, 1.0);
			r
		};
		let creek = reach(26.0, 0.001);
		let tributary = reach(400.0, 0.001);
		let trunk = reach(2500.0, 0.001);
		assert!((3.0..10.0).contains(&creek.channel_half_width));
		assert!(creek.depth < tributary.depth);
		assert!(creek.valley_floor_clearance < tributary.valley_floor_clearance);
		assert!(tributary.channel_half_width < 60.0);
		assert!(reach(400.0, 0.05).channel_half_width < tributary.channel_half_width);
		assert!(trunk.channel_half_width > 100.0);
		assert_eq!(reach(10000.0, 0.0).channel_half_width, BasinPlan::width_cap(&config));
	}

	#[test]
	fn drainage_conserves_catchment_across_open_and_closed_layouts() {
		for seed in 0..32 {
			let plan = fixture(seed, seed % 2 == 0);
			assert!(plan.is_valid(), "invalid seed {seed}");
			let outlets: Vec<_> =
				plan.points.iter().filter(|p| plan.candidate_outlets.contains(&p.key)).collect();
			assert_eq!(outlets.len(), 1);
			let area = 40960.0_f32.powi(2);
			assert!(
				(outlets[0].contributing_area - area).abs() < area * 1e-6,
				"unrouted catchment for seed {seed}"
			);
			assert!(plan.reaches.len() > 30);
		}
	}

	#[test]
	fn local_floodplain_recovers_below_a_confined_upstream_reach() -> anyhow::Result<()> {
		let mut reach = fixture(42, false)
			.reaches
			.first()
			.cloned()
			.ok_or_else(|| anyhow::anyhow!("missing reach fixture"))?;
		reach.key = 65; // Both banks open below the gorge.
		reach.channel_half_width = 80.0;
		reach.valley_half_width = 680.0;
		reach.valley_floor_clearance = 12.0;
		reach.grade_falloff = 200.0;
		reach.valley_path = (0..5).map(|i| Vec2::new(0.0, i as f32 * 1500.0)).collect();
		reach.valley_levels = vec![400.0, 300.0, 100.0, 95.0, 90.0];
		reach.valley_reference = vec![800.0, 600.0, 130.0, 110.0, 105.0];
		let calls = std::cell::Cell::new(0);
		reach.survey_floodplain(&|p| {
			calls.set(calls.get() + 1);
			let center = if p.y < 2500.0 { 600.0 } else { 110.0 };
			center + if p.x.abs() > 700.0 { 700.0 } else { 0.0 }
		});
		assert!(calls.get() <= 6 * reach.valley_path.len());
		let gorge = reach.valley_sections[1];
		let meadow = reach.valley_sections[3];
		for (above, below) in [(gorge.left, meadow.left), (gorge.right, meadow.right)] {
			assert!(below.width > above.width * 2.0);
			assert!(above.slope > 1.0 && below.slope < 0.25);
			assert!(below.relief_scale < above.relief_scale);
		}
		assert!(reach.valley_sections.iter().all(|s| {
			s.left.width <= reach.valley_half_width && s.right.width <= reach.valley_half_width
		}));
		let grading = reach.valley_grading();
		assert_eq!(
			grading.modify_elevation(810.0, 900.0, 4500.0),
			810.0,
			"remote high ridge outside local support must remain dry and unchanged"
		);
		Ok(())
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
		assert!((3..=6).contains(&lake.len()));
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
	fn lake_grade_fade_is_hidden_inside_hydraulic_coverage() {
		let plan = fixture(42, true);
		let mut checked = 0;
		for feature in &plan.features {
			let Some(grade) = &feature.lake_grade else {
				continue;
			};
			let floor = grade.modulation(&plan.points);
			assert_eq!(floor.lobes.len(), feature.point_keys.len());
			for lobe in &floor.lobes {
				for i in 0..128 {
					let angle = i as f32 * std::f32::consts::TAU / 128.0;
					let p = lobe.center + lobe.axis.rotate(Vec2::from_angle(angle) * lobe.radii);
					assert!(
						plan.points.iter().filter(|b| feature.point_keys.contains(&b.key)).any(
							|b| {
								crate::Ellipse {
									center: b.position,
									radii: b.radii - Vec2::splat(80.0),
									rotation: b.rotation,
								}
								.radial_norm(p) <= 1.0
							}
						),
						"grade fade exposes hydraulic boundary at {p:?}"
					);
				}
			}
			assert!((0.25..=1.0).contains(&grade.retained_relief));
			checked += 1;
		}
		assert_eq!(checked, 1);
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

	#[test]
	fn terrain_route_is_smooth_bounded_and_uses_a_fixed_survey_budget() {
		let bounds = Bounds2::from_xz(0.0, 0.0, 40_960.0, 40_960.0);
		let a = Vec2::new(5000.0, 20000.0);
		let b = Vec2::new(35000.0, 20000.0);
		let count = std::cell::Cell::new(0usize);
		let height = |p: Vec2| {
			count.set(count.get() + 1);
			let valley =
				20000.0 + 1200.0 * ((p.x - 5000.0) / 30000.0 * std::f32::consts::TAU).sin();
			(p.y - valley).abs() * 0.1
		};
		let config = BasinPlanningConfig::default();
		let path = BasinPlan::route(a, b, bounds, &config, &height);
		assert_eq!(path.first(), Some(&a));
		assert_eq!(path.last(), Some(&b));
		assert!(count.get() <= 119);
		assert!(path.len() <= config.max_path_vertices + 2);
		assert!(path.iter().all(|&p| bounds.contains(p)));
		let max_turn = path
			.windows(3)
			.map(|p| {
				let a = (p[1] - p[0]).normalize_or_zero();
				let b = (p[2] - p[1]).normalize_or_zero();
				a.dot(b).clamp(-1.0, 1.0).acos()
			})
			.fold(0.0, f32::max);
		assert!(max_turn < 0.45, "route turn {max_turn}");
		assert!(path.iter().any(|p| (p.y - 20000.0).abs() > 100.0));
	}

	#[test]
	fn route_simplification_preserves_endpoints_and_one_meter_corridor() {
		let distance = |p: Vec2, path: &[Vec2]| {
			path.windows(2)
				.map(|s| {
					let axis = s[1] - s[0];
					let t =
						((p - s[0]).dot(axis) / axis.length_squared().max(1e-12)).clamp(0.0, 1.0);
					p.distance(s[0] + axis * t)
				})
				.fold(f32::INFINITY, f32::min)
		};
		for amplitude in [0.0, 0.75, 100.0, 600.0] {
			let original: Vec<_> = (0..129)
				.map(|i| {
					let t = i as f32 / 128.0;
					Vec2::new(
						-18000.0 + 7000.0 * t,
						25000.0 + amplitude * (t * std::f32::consts::TAU).sin(),
					)
				})
				.collect();
			let simplified = BasinPlan::simplify_route(&original, 0.99, None);
			assert_eq!(simplified.first(), original.first());
			assert_eq!(simplified.last(), original.last());
			assert!(simplified.len() < original.len());
			if amplitude == 0.0 {
				assert_eq!(simplified.len(), 2);
			}
			// Check both directions, including between original vertices: the
			// replacement must stay in the selected route's one-metre corridor.
			for (from, to) in [(&original, &simplified), (&simplified, &original)] {
				for segment in from.windows(2) {
					for i in 0..=32 {
						let p = segment[0].lerp(segment[1], i as f32 / 32.0);
						assert!(distance(p, to) <= 1.0, "amplitude={amplitude}, p={p:?}");
					}
				}
			}
		}
	}

	#[test]
	fn simplified_routes_keep_exact_shared_graph_junctions() {
		for seed in [42, 71, 127] {
			let plan = fixture(seed, seed == 42);
			assert!(plan.is_valid());
			for reach in &plan.reaches {
				let from = plan.points.iter().find(|p| p.key == reach.from);
				let to = plan.points.iter().find(|p| p.key == reach.to);
				assert_eq!(reach.path.first().copied(), from.map(|p| p.position));
				assert_eq!(reach.path.last().copied(), to.map(|p| p.position));
				assert!(reach
					.levels
					.first()
					.zip(from)
					.is_some_and(|(level, p)| (level - p.surface).abs() < 0.001));
				assert!(reach
					.levels
					.last()
					.zip(to)
					.is_some_and(|(level, p)| (level - p.surface).abs() < 0.001));
				assert!(reach.path.len() <= BasinPlanningConfig::default().max_path_vertices + 2);
			}
		}
	}

	#[test]
	fn hydraulic_grade_follows_downhill_relief_instead_of_an_endpoint_ramp() {
		let point = |key, position, surface| BasinPoint {
			key: BasinPointKey(key),
			position,
			surface,
			radii: Vec2::ZERO,
			rotation: 0.0,
			depth: 8.0,
			contributing_area: 400.0e6, // Mature reach with the full 8 m bed depth.
			lake_group: None,
		};
		let from = point(1, Vec2::ZERO, 894.0);
		let to = point(2, Vec2::new(4000.0, 0.0), 94.0);
		let path: Vec<_> = (0..5).map(|i| Vec2::new(i as f32 * 1000.0, 0.0)).collect();
		let heights = vec![900.0, 890.0, 550.0, 200.0, 100.0];
		let reach = BasinReach {
			sediment: 0.5,
			key: 1,
			from: from.key,
			to: to.key,
			path: path.clone(),
			levels: Vec::new(),
			terrain_reference: Vec::new(),
			valley_path: Vec::new(),
			valley_levels: Vec::new(),
			valley_reference: Vec::new(),
			channel_bends: Vec::new(),
			channel_half_width: 40.0,
			valley_half_width: 150.0,
			valley_floor_clearance: 12.0,
			valley_side_slope: 0.2,
			valley_sections: Vec::new(),
			grade_falloff: 700.0,
			depth: 8.0,
			contributing_area: 400.0e6, // Mature reach with the full 8 m bed depth.
		};
		let mut plan = BasinPlan::empty(Bounds2::from_xz(-10000.0, -10000.0, 10000.0, 10000.0), 0);
		plan.points = vec![from, to];
		plan.reaches = vec![reach];
		// Exercise the real ordering: survey → joint simplification → mouth
		// insertion → terrain-following grade. Direct grade calls missed this.
		plan.solve(&BasinPlanningConfig::default(), &|p| {
			terrain_stamps::grade_along_polyline(&path, &heights, p, 0.0)
		});
		let reach = &plan.reaches[0];
		assert_eq!(reach.valley_path, path);
		assert_eq!(reach.valley_reference, heights);
		assert_eq!(reach.levels.first(), Some(&894.0));
		assert_eq!(reach.levels.last(), Some(&94.0));
		assert!(reach.levels.windows(2).all(|p| p[0] >= p[1]));
		assert!(
			reach.valley_levels[1] > 880.0,
			"an endpoint ramp would cut the shoulder down to694m"
		);
		for (&surface, &terrain) in reach.valley_levels.iter().zip(&heights) {
			assert!((terrain - surface - 6.0).abs() < 0.001);
		}
		let linear_heights = [900.0, 700.0, 500.0, 300.0, 100.0];
		assert_eq!(BasinPlan::simplify_route(&path, 0.99, Some(&linear_heights)).len(), 2);
	}

	#[test]
	fn small_route_budgets_are_honored_before_mouth_splits() {
		let bounds = Bounds2::from_xz(0.0, 0.0, 40_960.0, 40_960.0);
		let a = Vec2::new(5000.0, 18000.0);
		let b = Vec2::new(25000.0, 18000.0);
		for budget in [2, 3, 4, 5, 8, 9, 10, 17, 33, 68] {
			let config = BasinPlanningConfig { max_path_vertices: budget, ..Default::default() };
			let path = BasinPlan::route(a, b, bounds, &config, &|p| p.y * 0.01);
			assert!(path.len() <= budget, "budget={budget}, vertices={}", path.len());
			assert_eq!(path.first(), Some(&a));
			assert_eq!(path.last(), Some(&b));
		}
	}

	#[test]
	fn deep_incisions_reserve_broader_shoulders_without_leaving_owner() {
		let plan = fixture(71, false);
		assert!(plan.is_valid());
		assert!(plan.reaches.iter().any(|r| r.grade_falloff > 1000.0));
		assert!(plan.reaches.iter().all(|r| r.valley_half_width + r.grade_falloff >= 700.0));
		let mut widths: Vec<_> = plan.reaches.iter().map(|r| r.grade_falloff as u32).collect();
		widths.sort();
		widths.dedup();
		assert!(widths.len() > 3);
	}
}
