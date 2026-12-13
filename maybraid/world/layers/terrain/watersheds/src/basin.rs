//! Bounded, immutable drainage proposals and their canonical resolved graph.
//!
//! The planner samples only its supplied regional evaluator. Growth keys and
//! flow direction are independent: proposals survey local sinks; the owning
//! complex joins them, then solves shared levels and accumulated catchment.

pub mod corridors;
pub mod falls;
mod junctions;
mod network;
pub mod routing;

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
	/// Final wet centerline, including channel bends and lake-mouth cuts.
	pub path: Vec<Vec2>,
	pub levels: Vec<f32>,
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
	/// Local floor widths / shoulder slopes on valley_path. Scalar width is the maximum support.
	pub valley_half_widths: Vec<f32>,
	pub valley_side_slopes: Vec<f32>,
	pub grade_falloff: f32,
	pub depth: f32,
	pub contributing_area: f32,
}

impl BasinReach {
	fn proposed(from: BasinPointKey, to: BasinPointKey, path: Vec<Vec2>) -> Self {
		Self {
			key: from.0,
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
			valley_half_widths: Vec::new(),
			valley_side_slopes: Vec::new(),
			grade_falloff: 700.0,
			depth: 8.0,
			contributing_area: 0.0,
		}
	}

	/// Shared immutable broad-valley recipe for local bank surveys and realization.
	pub fn valley_grading(&self) -> terrain_stamps::RegionPolylineGradingModulation {
		use terrain_stamps::{PolylineRegion, Region2D, RegionPolylineGradingModulation};
		RegionPolylineGradingModulation::new(
			Region2D::Polyline(PolylineRegion::new(
				self.valley_path.clone(),
				self.valley_half_width,
			)),
			self.valley_path.clone(),
			self.valley_levels.iter().map(|h| h + self.valley_floor_clearance).collect(),
			0.0,
			self.grade_falloff,
		)
		.with_node_blend(120.0)
		.with_cross_slope(self.valley_side_slope)
		.with_cross_sections(
			self.valley_half_width,
			&self.valley_half_widths,
			&self.valley_side_slopes,
		)
		.with_retained_relief(self.valley_reference.clone(), 0.45, Vec2::new(-8.0, 24.0))
		.depression_only()
	}

	/// Six lateral coarse probes per station; no fine terrain or adaptive search.
	/// Local incision and hydraulic grade narrow only their own shoulders.
	fn survey_floodplain(&mut self, height: &impl Fn(Vec2) -> f32) {
		self.valley_half_widths.clear();
		self.valley_side_slopes.clear();
		let n = self.valley_path.len();
		for i in 0..n {
			let lo = i.saturating_sub(1);
			let hi = (i + 1).min(n - 1);
			let span = self.valley_path[hi] - self.valley_path[lo];
			let tangent = span.normalize_or_zero();
			let side = Vec2::new(-tangent.y, tangent.x);
			let grade =
				(self.valley_levels[hi] - self.valley_levels[lo]).abs() / span.length().max(1.0);
			let incision =
				(self.valley_reference[i] - self.valley_levels[i] - self.valley_floor_clearance)
					.max(0.0);
			let confinement =
				(incision / 360.0).clamp(0.0, 1.0).max((grade / 0.055).clamp(0.0, 1.0));
			let minimum = (self.channel_half_width * 1.6).min(self.valley_half_width);
			let desired = (self.channel_half_width * (7.0 - 4.5 * confinement))
				.clamp(minimum, self.valley_half_width);
			let mut room = desired;
			for sign in [-1.0, 1.0] {
				for fraction in [1.0 / 3.0, 2.0 / 3.0, 1.0] {
					let distance = desired * fraction;
					let rise = height(self.valley_path[i] + side * distance * sign)
						- self.valley_reference[i];
					// Nearby rising terrain limits the floor, not distant valley walls.
					if !rise.is_finite() || rise > 24.0 + distance * 0.12 {
						room = room.min((distance - desired / 3.0).max(minimum));
						break;
					}
				}
			}
			self.valley_half_widths.push(room.max(minimum));
			let bank_confinement = confinement.max(1.0 - room / desired.max(1.0));
			self.valley_side_slopes.push(0.12 + 1.33 * bank_confinement);
		}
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
				let radii = point.radii + Vec2::splat(width + 64.0);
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
					(self.terrain_reference[k] - 6.0).clamp(floor, ceiling)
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
	/// A single broad depression retains incoming relief instead of imposing
	/// the outline and radial bed of each hydraulic support primitive.
	pub lake_grade: Option<BasinLakeGrade>,
}

#[derive(Debug, Clone)]
pub struct BasinLakeGrade {
	pub center: Vec2,
	pub radii: Vec2,
	pub rotation: f32,
	/// Surveyed regional datum and its designed bed level, in world metres.
	pub reference_height: f32,
	pub reference_level: f32,
	/// Retain regional relief around the reference; never erase it completely.
	pub retained_relief: f32,
	pub falloff: f32,
	pub bed_features: Vec<BasinBedFeature>,
}

/// Submerged sediment shelf or deeper trough tied to the drainage graph.
#[derive(Debug, Clone)]
pub struct BasinBedFeature {
	pub path: Vec<Vec2>,
	pub reference: Vec<f32>,
	pub level: f32,
	pub water_level: f32,
	pub half_width: f32,
	pub falloff: f32,
	pub shelf: bool,
}

impl BasinBedFeature {
	pub fn bounds(&self) -> Bounds2 {
		let pad = Vec2::splat(self.half_width + self.falloff);
		Bounds2 {
			min: self.path.iter().copied().fold(Vec2::splat(f32::INFINITY), Vec2::min) - pad,
			max: self.path.iter().copied().fold(Vec2::splat(f32::NEG_INFINITY), Vec2::max) + pad,
		}
	}

	pub fn modulation(&self) -> terrain_stamps::RegionPolylineGradingModulation {
		let m = terrain_stamps::RegionPolylineGradingModulation::new(
			terrain_stamps::Region2D::Polyline(terrain_stamps::PolylineRegion::new(
				self.path.clone(),
				self.half_width,
			)),
			self.path.clone(),
			vec![self.level; self.path.len()],
			0.0,
			self.falloff,
		)
		.with_node_blend(120.0)
		.with_retained_relief(
			self.reference.clone(),
			0.5,
			if self.shelf { Vec2::new(-8.0, 6.0) } else { Vec2::new(-35.0, 35.0) },
		);
		if self.shelf {
			m.raise_only()
		} else {
			// Bathymetry can deepen existing water, not erase an emergent ridge.
			// Protected hydro necks remain the sole deliberate dry crossing.
			m.depression_only().below_water_only(self.water_level, 20.0)
		}
	}
}

impl BasinLakeGrade {
	pub fn modulation(&self) -> terrain_stamps::RegionAffineModulation {
		terrain_stamps::RegionAffineModulation::new(
			terrain_stamps::Region2D::Ellipse(terrain_stamps::EllipseRegion {
				center: self.center,
				radii: self.radii,
				rotation: self.rotation,
			}),
			self.retained_relief,
			self.reference_level - self.retained_relief * self.reference_height,
			0.0,
			self.falloff,
		)
	}

	pub fn bounds(&self) -> Bounds2 {
		let (min, max) =
			crate::Ellipse { center: self.center, radii: self.radii, rotation: self.rotation }
				.aabb();
		// Ellipse's approximate distance requires the aspect factor for support.
		let pad = self.falloff * self.radii.max_element() / self.radii.min_element();
		let mut bounds = Bounds2 { min: min - Vec2::splat(pad), max: max + Vec2::splat(pad) };
		for feature in &self.bed_features {
			let b = feature.bounds();
			bounds.min = bounds.min.min(b.min);
			bounds.max = bounds.max.max(b.max);
		}
		bounds
	}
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
			max_path_vertices: 96,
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
			falls: Vec::new(),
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
		let lake_margin = radius * 4.1 + reserve;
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
		// Survey opposing shoulders to align the reservoir with the incoming
		// valley. No noise field is introduced here: relief chooses the axis.
		let rotation = (0..16)
			.map(|i| {
				let angle = i as f32 * std::f32::consts::PI / 16.0;
				let d = Vec2::from_angle(angle) * radius * 1.25;
				(angle, height(lake_center + d) + height(lake_center - d))
			})
			.min_by(|a, b| a.1.total_cmp(&b.1))
			.map(|(angle, _)| angle)
			.unwrap_or(0.0);
		let axis = Vec2::from_angle(rotation);
		let side = Vec2::new(-axis.y, axis.x);
		// A single low center is not representative of a large reservoir. Survey
		// a fixed ellipse lattice and retain bounded relief around its robust
		// upper datum. This floods the broad valley while high ridges can survive.
		let lake_radii = Vec2::new(1.82, 1.05) * radius;
		let mut survey = Vec::with_capacity(117);
		for z in 0..9 {
			for x in 0..13 {
				let p = Vec2::new(x as f32 / 6.0 - 1.0, z as f32 / 4.0 - 1.0);
				if p.length_squared() <= 1.0 {
					let world = lake_center + axis * p.x * lake_radii.x + side * p.y * lake_radii.y;
					let h = height(world);
					if h.is_finite() {
						survey.push(h);
					}
				}
			}
		}
		if survey.is_empty() {
			return Self::empty(bounds, seed);
		}
		survey.sort_by(f32::total_cmp);
		let quantile = |fraction: f32| survey[((survey.len() - 1) as f32 * fraction) as usize];
		let relief = (quantile(0.9) - quantile(0.1)).max(160.0);
		let mut lake_grade = BasinLakeGrade {
			center: lake_center,
			radii: lake_radii,
			rotation,
			reference_height: quantile(0.8),
			reference_level: low - 60.0,
			retained_relief: (160.0 / relief).clamp(0.25, 1.0),
			// The complete affine fade fits behind the existing hydraulic union,
			// with >100 m at its long-axis tips for warp/shore blend. Enlarging the
			// visible basin must not expose the hydraulic support as a crisp edge.
			falloff: radius * 0.45,
			bed_features: Vec::new(),
		};
		// Broad hydraulic support exceeds the terrain-relative depression. Its
		// ellipses should lie behind dry ground, not define the visible shoreline.
		for (i, offset) in [0.0, -0.65, 0.65].into_iter().enumerate() {
			let position = lake_center + axis * radius * offset;
			let radii = Vec2::new(2.0, 1.8) * radius;
			let key = if i == 0 { root_key } else { BasinPointKey(body | (0xf0 + i as u64)) };
			if i == 0 {
				if let Some(p) = result.points.iter_mut().find(|p| p.key == key) {
					p.surface = low;
					p.radii = radii;
					p.rotation = rotation;
					p.depth = 500.0;
					p.lake_group = Some(lake_key);
				}
			} else {
				result.points.push(BasinPoint {
					key,
					position,
					surface: low,
					radii,
					rotation,
					depth: 500.0,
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
		let mut edges = Vec::new();
		let mut accepted = Vec::new();
		for (i, sink) in sinks.iter().enumerate() {
			if i > 0 {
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
			result.reaches.push(BasinReach::proposed(from, to, path));
		}
		result.align_junctions(config, &lake_grade, lake_key, low, &height);
		// Reject malformed proposal graphs as a unit, never publish a
		// partially connected complex after a missing node or cycle.
		if result.reserve_network(config, &height).is_none() {
			return Self::empty(bounds, seed);
		}
		result.solve(config, &height);

		result.author_lake_bed(&mut lake_grade, lake_key, low, &height);
		result.describe_features(body, reserve, lake_key, lake_grade);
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

	fn solve(&mut self, config: &BasinPlanningConfig, height: &impl Fn(Vec2) -> f32) {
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
				self.points[j].contributing_area += r.contributing_area;
				r.channel_half_width = (18.0 + r.contributing_area.sqrt() * 0.006)
					.clamp(30.0, Self::width_cap(config));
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
				r.valley_half_width =
					(r.channel_half_width * 7.0).clamp(180.0, 1100.0).min(available * 0.55);
				r.grade_falloff = (700.0 + relief * 5.0)
					.min(config.allocation_size() * 0.25)
					.min((available - r.valley_half_width).max(1.0));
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
				let grading = r.valley_grading();
				let channel = routing::ChannelRoute::build(
					&valley,
					self.bounds,
					r.channel_half_width,
					config.correction_reserve,
					r.key,
					config.max_path_vertices.max(valley.path.len()),
					|p| {
						// Lake interiors retain their existing neck and residual
						// terrain. Reject local bends there rather than moving
						// a narrow carve through an island at a flat water datum.
						let inside_lake = self.points.iter().any(|point| {
							point.radii.min_element() > 0.0
								&& point.lake_group.is_some()
								&& crate::Ellipse {
									center: point.position,
									radii: point.radii + Vec2::splat(r.channel_half_width + 64.0),
									rotation: point.rotation,
								}
								.radial_norm(p) <= 1.0
						});
						if inside_lake {
							f32::INFINITY
						} else {
							grading.modify_elevation(height(p), p.x, p.y)
						}
					},
				);
				if !channel.bends.is_empty()
					&& network::Corridor::new(r, &channel.path, r.channel_half_width, &self.points)
						.fits(reserved.values())
				{
					let survey_path = channel.path.clone();
					let reference: Vec<_> = channel
						.distances
						.iter()
						.map(|&s| valley.sample(&valley.reference, s))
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
					r.valley_levels = valley
						.distances
						.iter()
						.map(|&s| routing::ValleyRoute::sample_values(&distances, &r.levels, s))
						.collect();
				}
				// Endpoints belong to the graph. Even a t=1 lerp can lose
				// a low bit when the terminal plunge crosses zero elevation.
				r.valley_levels[0] = self.points[i].surface;
				let last = r.valley_levels.len() - 1;
				r.valley_levels[last] = self.points[j].surface;
				reserved.insert(
					r.from,
					network::Corridor::new(r, &r.path, r.channel_half_width, &self.points),
				);
			}
		}
	}

	fn author_lake_bed(
		&self,
		grade: &mut BasinLakeGrade,
		group: u64,
		water: f32,
		height: &impl Fn(Vec2) -> f32,
	) {
		fn at(path: &[Vec2], distance: f32) -> Vec2 {
			let mut remaining = distance.max(0.0);
			for edge in path.windows(2) {
				let length = edge[0].distance(edge[1]);
				if remaining <= length {
					return edge[0].lerp(edge[1], remaining / length.max(0.001));
				}
				remaining -= length;
			}
			path.last().copied().unwrap_or(Vec2::ZERO)
		}
		let base = grade.modulation();
		let bed_at = |p: Vec2| base.modify_elevation(height(p), p.x, p.y);
		let mut inlets: Vec<_> = self
			.reaches
			.iter()
			.filter(|r| {
				self.points.iter().any(|p| p.key == r.to && p.lake_group == Some(group))
					&& self.points.iter().any(|p| p.key == r.from && p.lake_group != Some(group))
			})
			.collect();
		inlets.sort_by(|a, b| {
			b.contributing_area.total_cmp(&a.contributing_area).then(a.key.cmp(&b.key))
		});
		let mut directions: Vec<Vec2> = Vec::new();
		for reach in inlets.into_iter().take(6) {
			if directions.len() == 3 {
				break;
			}
			let direction = (reach.path[0] - grade.center).normalize_or_zero();
			if directions.iter().any(|d| d.dot(direction) > 0.75) {
				continue;
			}
			let length: f32 = reach.path.windows(2).map(|p| p[0].distance(p[1])).sum();
			let start = (length - 12000.0).max(0.0);
			let mut previous = start;
			let mut mouth = None;
			// Locate the actual terrain-contour shore on this inlet, not the
			// boundary of an invisible hydraulic ellipse. Fixed work, no retries.
			for i in 0..=16 {
				let distance = start + (length - start) * i as f32 / 16.0;
				if bed_at(at(&reach.path, distance)) < water - 4.0 {
					let mut dry = previous;
					let mut wet = distance;
					for _ in 0..6 {
						let mid = (dry + wet) * 0.5;
						if bed_at(at(&reach.path, mid)) < water - 4.0 {
							wet = mid;
						} else {
							dry = mid;
						}
					}
					mouth = Some(wet + 80.0);
					break;
				}
				previous = distance;
			}
			let Some(start) = mouth else {
				continue;
			};
			let end = (start + 1300.0).min(length);
			if end - start < 350.0 {
				continue;
			}
			let mut path = vec![at(&reach.path, start)];
			let mut distance = 0.0;
			for edge in reach.path.windows(2) {
				distance += edge[0].distance(edge[1]);
				if distance > start && distance < end {
					path.push(edge[1]);
				}
			}
			path.push(at(&reach.path, end));
			let shelf = BasinBedFeature {
				reference: path.iter().map(|&p| bed_at(p)).collect(),
				path,
				level: water - (8.0 + 10.0 / (1.0 + reach.contributing_area / 1.0e8)),
				water_level: water,
				half_width: (reach.channel_half_width * 3.2).clamp(300.0, 620.0),
				falloff: 420.0,
				shelf: true,
			};
			let b = shelf.bounds();
			if self.bounds.contains(b.min) && self.bounds.contains(b.max) {
				grade.bed_features.push(shelf);
				directions.push(direction);
			}
		}
		// A deeper axial trough follows the same valley-aligned route already
		// occupied by protected lake necks. Shelves remain beside this channel.
		let axis = Vec2::from_angle(grade.rotation);
		let path = vec![
			grade.center - axis * grade.radii.x * 0.36,
			grade.center,
			grade.center + axis * grade.radii.x * 0.36,
		];
		grade.bed_features.push(BasinBedFeature {
			reference: path.iter().map(|&p| bed_at(p)).collect(),
			path,
			level: water - 240.0,
			water_level: water,
			half_width: 180.0,
			falloff: 520.0,
			shelf: false,
		});
	}

	fn describe_features(
		&mut self,
		body: u64,
		reserve: f32,
		lake_key: u64,
		lake_grade: BasinLakeGrade,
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
			let grade = (group == lake_key).then(|| lake_grade.clone());
			if let Some(g) = &grade {
				let bounds = g.bounds();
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
		reach.channel_half_width = 80.0;
		reach.valley_half_width = 800.0;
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
		assert!(reach.valley_half_widths[3] > reach.valley_half_widths[1] * 2.0);
		assert!(reach.valley_side_slopes[1] > 1.0 && reach.valley_side_slopes[3] < 0.25);
		assert!(reach.valley_half_widths.iter().all(|w| *w <= reach.valley_half_width));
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
		assert_eq!(lake.len(), 3);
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
			let axis = Vec2::from_angle(grade.rotation);
			let side = Vec2::new(-axis.y, axis.x);
			let fade_radii = grade.radii * (1.0 + grade.falloff / grade.radii.min_element());
			for i in 0..128 {
				let angle = i as f32 * std::f32::consts::TAU / 128.0;
				let p = grade.center
					+ axis * angle.cos() * fade_radii.x
					+ side * angle.sin() * fade_radii.y;
				assert!(
					plan.points.iter().filter(|b| feature.point_keys.contains(&b.key)).any(|b| {
						crate::Ellipse {
							center: b.position,
							radii: b.radii - Vec2::splat(80.0),
							rotation: b.rotation,
						}
						.radial_norm(p) <= 1.0
					}),
					"grade fade exposes hydraulic boundary at {p:?}"
				);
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
			contributing_area: 1.0,
			lake_group: None,
		};
		let from = point(1, Vec2::ZERO, 894.0);
		let to = point(2, Vec2::new(4000.0, 0.0), 94.0);
		let path: Vec<_> = (0..5).map(|i| Vec2::new(i as f32 * 1000.0, 0.0)).collect();
		let heights = vec![900.0, 890.0, 550.0, 200.0, 100.0];
		let reach = BasinReach {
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
			valley_half_widths: Vec::new(),
			valley_side_slopes: Vec::new(),
			grade_falloff: 700.0,
			depth: 8.0,
			contributing_area: 1.0,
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
