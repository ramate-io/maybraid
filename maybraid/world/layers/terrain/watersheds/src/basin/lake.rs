//! Bounded regional lake survey. Hydraulic nodes own the footprint and depths
//! used by the inlet survey, final terrain grade and standing water alike.

mod bed;
pub use bed::BasinBedFeature;

use crate::basin::{BasinPlan, BasinPlanningConfig, BasinPoint, BasinPointKey};
use bevy_math::Vec2;
use procedural_common::{NoiseParams, NoiseType, SeededHash};
use std::f32::consts::TAU;
use std::sync::Arc;
use terrain_stamps::{LakeShore, LandformEnvelopeModulation, LandformLobe, RegionNoise};

// The low byte is reserved by BasinPlan::spatial_key. The two main arms
// and optional bays use consecutive slots above GROUP_SLOT.
pub(super) const GROUP_SLOT: u64 = 0xf0;
pub(super) const TERMINAL_SLOT: u64 = 0xfe;
pub(super) const TERMINAL_RADIUS: f32 = 280.0;
pub(super) const TERMINAL_DEPTH: f32 = 15.0;
pub(super) const MOUTH_PAD: f32 = 64.0;
const SPILLWAY_LENGTH: f32 = 3.5;
const BEARINGS: usize = 32;
const OPPOSITE: usize = BEARINGS / 2;
const STEP: f32 = TAU / BEARINGS as f32;
const SURVEY_RADIUS: f32 = 1.25;
const MIN_SEPARATION: usize = 5; // bearings, just over 56 degrees
const MAX_SIDE_BAYS: usize = 3;
const MAIN_ARMS: usize = 2;
const _: () = assert!(GROUP_SLOT + ((MAIN_ARMS + MAX_SIDE_BAYS) as u64) < TERMINAL_SLOT);
const MAX_TURN: f32 = 0.32;
const ROOT_RADII: Vec2 = Vec2::new(1.7, 1.35);
const MIN_BASIN_WIDTH_RATIO: f32 = 0.70;
const ARM_SEARCH_STEPS: usize = 3;
const CONTOUR_SCALE: f32 = 0.9;
const CONTOUR_OCTAVES: u32 = 3;
const CONTOUR_WARP: f32 = 0.92;
const ROOT_DEPTH: f32 = 75.0;
const GRADE_INSET: f32 = 180.0;
const SHORE_EXPOSURE_M: f32 = 1_600.0;
const BEACH_PATCH_M: f32 = 900.0;
const BEACH_SALT: u32 = 0xbeac;
const SHORE_SALT: u32 = 0x51de;
const CORE_FRACTION: f32 = 0.56;
const DATUM_QUANTILE: f32 = 0.8;
const BAY_RISE_LIMIT: f32 = 0.8;
const RELIEF_TAIL: f32 = 0.1;
const RELIEF_BUDGET: f32 = 160.0;
const MIN_RETAINED_RELIEF: f32 = 0.25;

/// Sizes and center offsets are in units of the configured lake radius.
/// Every arm overlaps the central bowl, even at its furthest offset.
struct Arm {
	offset: (f32, f32),
	length: (f32, f32),
	width: (f32, f32),
	depth: (f32, f32),
}

const MAIN: Arm =
	Arm { offset: (1.16, 1.32), length: (1.45, 1.62), width: (0.68, 1.23), depth: (55.0, 110.0) };
// Secondary valleys cut into the flank of the central basin. Pull the
// smaller bowls inward so their tips form coves rather than round satellites.
const BAY: Arm =
	Arm { offset: (0.66, 1.10), length: (0.78, 1.12), width: (0.48, 0.82), depth: (25.0, 62.0) };

#[derive(Debug, Clone)]
pub struct BasinLakeGrade {
	pub center: Vec2,
	pub rotation: f32,
	pub reference_height: f32,
	/// Designed bed level of the central node at the surveyed datum.
	pub reference_level: f32,
	pub retained_relief: f32,
	pub bed_features: Vec<BasinBedFeature>,
	/// Independent outlet trees rooted at the parent surface. Their rainfall
	/// is already included in regional totals.
	pub catchments: Vec<BasinPlan>,
	group: u64,
	contour: Arc<RegionNoise>,
}

impl BasinLakeGrade {
	pub(super) fn allocation_radius() -> f32 {
		let reach = |arm: &Arm| arm.offset.1 + arm.length.1.hypot(arm.width.1);
		ROOT_RADII.length().max(reach(&MAIN)).max(reach(&BAY))
	}

	/// The terminal bowl has a different water level. Keep both mouth
	/// intervals disjoint, including on smaller-than-default allocations.
	pub(super) fn spillway_distance(radius: f32) -> f32 {
		let furthest = (MAIN.offset.1 + MAIN.length.1)
			.max(BAY.offset.1 + BAY.length.1)
			.max(ROOT_RADII.max_element());
		let mouth = BasinPlanningConfig::MAX_CHANNEL_HALF_WIDTH + MOUTH_PAD;
		let minimum = radius * furthest + TERMINAL_RADIUS + 2.0 * mouth + MOUTH_PAD;
		(radius * SPILLWAY_LENGTH).max(minimum)
	}

	/// One normalized blend, so neither the cut nor the attenuation of native
	/// relief compounds at overlaps. Keep the whole fade inside the water
	/// support, leaving room for shore noise and the minimum-containment rim.
	pub fn modulation(&self, points: &[BasinPoint]) -> LandformEnvelopeModulation {
		let bowls = points
			.iter()
			.filter(|p| p.lake_group == Some(self.group) && p.radii.min_element() > 0.0);
		let shore = bowls.clone().next().map(|root| {
			Arc::new(LakeShore {
				water: root.surface,
				sediment: RegionNoise::from_seed(
					(self.group ^ (self.group >> 32)) as u32 ^ BEACH_SALT,
					BEACH_PATCH_M.recip(),
					1.0,
				),
				exposure: RegionNoise::from_seed(
					(self.group ^ (self.group >> 32)) as u32 ^ SHORE_SALT,
					SHORE_EXPOSURE_M.recip(),
					1.0,
				),
			})
		});
		let lobes = bowls
			.map(|p| {
				let inset = GRADE_INSET.min(p.radii.min_element() * (1.0 - CORE_FRACTION));
				LandformLobe {
					center: p.position,
					radii: p.radii - Vec2::splat(inset),
					axis: Vec2::from_angle(p.rotation),
					core: CORE_FRACTION,
					level: p.surface - p.depth - self.retained_relief * self.reference_height,
					tilt: Vec2::ZERO,
				}
			})
			.collect();
		LandformEnvelopeModulation {
			lobes,
			retained_relief: self.retained_relief,
			crest: None,
			bluff: None,
			shore,
			contour: Some(self.contour.clone()),
		}
	}
}

impl BasinPlan {
	/// Choose a low pair of opposing shoulders, then independently follow each
	/// valley arm. The remaining low sectors can admit additional side bays.
	pub(super) fn survey_lake(
		&mut self,
		root: BasinPointKey,
		group: u64,
		water: f32,
		radius: f32,
		height: &impl Fn(Vec2) -> f32,
	) -> Option<BasinLakeGrade> {
		let sink = self.points.iter_mut().find(|p| p.key == root)?;
		let center = sink.position;
		let hash = SeededHash::new((group ^ (group >> u32::BITS)) as u32);
		let [orientation, broadness, branching] = std::array::from_fn(|i| hash.unit(i as u32));
		let basin_width = MIN_BASIN_WIDTH_RATIO + (1.0 - MIN_BASIN_WIDTH_RATIO) * broadness;
		let angle = |i: usize| (i as f32 + orientation) * STEP;
		let ring: [f32; BEARINGS] = std::array::from_fn(|i| {
			height(center + Vec2::from_angle(angle(i)) * radius * SURVEY_RADIUS)
		});
		if !ring.iter().all(|h| h.is_finite()) {
			return None;
		}
		let pair_cost = |i: usize| ring[i] + ring[i + OPPOSITE];
		let axis = (0..OPPOSITE).min_by(|&a, &b| pair_cost(a).total_cmp(&pair_cost(b)))?;
		let rotation = angle(axis);
		sink.surface = water;
		sink.radii = ROOT_RADII * Vec2::new(1.0, basin_width) * radius;
		sink.rotation = rotation;
		sink.depth = ROOT_DEPTH;
		sink.lake_group = Some(group);

		let mut sectors = Vec::new();
		for i in [axis, axis + OPPOSITE] {
			let nearby = (0..=2 * ARM_SEARCH_STEPS)
				.map(|j| (i + j + BEARINGS - ARM_SEARCH_STEPS) % BEARINGS);
			sectors.push(nearby.min_by(|&a, &b| ring[a].total_cmp(&ring[b]))?);
		}
		let mut ranked = std::array::from_fn::<_, BEARINGS, _>(|i| i);
		ranked.sort_by(|&a, &b| ring[a].total_cmp(&ring[b]));
		let low = ring[ranked[0]];
		let relief = (ring[ranked[BEARINGS - 1]] - low).max(1.0);
		let bay_budget = (branching * MAX_SIDE_BAYS as f32).round() as usize;
		for i in ranked {
			if sectors.len() == MAIN_ARMS + bay_budget || ring[i] > low + relief * BAY_RISE_LIMIT {
				break;
			}
			if sectors.iter().all(|&j| {
				let gap = i.abs_diff(j);
				gap.min(BEARINGS - gap) >= MIN_SEPARATION
			}) {
				sectors.push(i);
			}
		}

		for (arm, i) in sectors.into_iter().enumerate() {
			let shape = if arm < MAIN_ARMS { &MAIN } else { &BAY };
			let [turn, distance, span, breadth, incision, rotation] =
				std::array::from_fn(|property| hash.unit_i32(i as i32, property as i32));
			let lerp = |(min, max): (f32, f32), t: f32| min + (max - min) * t;
			// Give lower terrain more room and deeper water. Allow bends on
			// level terrain without introducing an additional noise field.
			let room = 1.0 - (ring[i] - low) / relief;
			let bearing = angle(i) + (turn - 0.5) * STEP;
			let offset = lerp(shape.offset, distance);
			let length = lerp(shape.length, span);
			let width = lerp(shape.width, (room * basin_width + breadth) * 0.5);
			let depth = lerp(shape.depth, (room + incision) * 0.5);
			self.points.push(BasinPoint {
				key: BasinPointKey(group + arm as u64 + 1),
				position: center + Vec2::from_angle(bearing) * radius * offset,
				surface: water,
				radii: Vec2::new(length, width) * radius,
				rotation: bearing + (2.0 * rotation - 1.0) * MAX_TURN,
				depth,
				contributing_area: 0.0,
				lake_group: Some(group),
			});
		}

		// A robust upper datum floods the broad lowlands while high ridges
		// survive. Survey only the selected nodes, before solving the network.
		const SPOKES: usize = 8;
		const RINGS: [f32; 2] = [0.4, 0.8];
		let mut survey = Vec::new();
		for point in self.points.iter().filter(|p| p.lake_group == Some(group)) {
			let axis = Vec2::from_angle(point.rotation);
			for i in 0..SPOKES {
				let spoke =
					axis.rotate(Vec2::from_angle(TAU * i as f32 / SPOKES as f32) * point.radii);
				for fraction in RINGS {
					let h = height(point.position + spoke * fraction);
					if h.is_finite() {
						survey.push(h);
					}
				}
			}
		}
		if survey.is_empty() {
			return None;
		}
		survey.sort_by(f32::total_cmp);
		let quantile = |fraction: f32| survey[((survey.len() - 1) as f32 * fraction) as usize];
		let relief = (quantile(1.0 - RELIEF_TAIL) - quantile(RELIEF_TAIL)).max(RELIEF_BUDGET);
		Some(BasinLakeGrade {
			group,
			contour: Arc::new(RegionNoise::from_params(NoiseParams {
				seed: hash.seed as i32,
				frequency: (radius * CONTOUR_SCALE).recip(),
				amplitude: CONTOUR_WARP,
				octaves: CONTOUR_OCTAVES,
				noise_type: NoiseType::Perlin,
			})),
			center,
			rotation,
			reference_height: quantile(DATUM_QUANTILE),
			reference_level: water - ROOT_DEPTH,
			retained_relief: (RELIEF_BUDGET / relief).max(MIN_RETAINED_RELIEF),
			bed_features: Vec::new(),
			catchments: Vec::new(),
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use procedural_common::Bounds2;
	use std::collections::BTreeSet;

	fn fixture(seed: u32, across: Vec2) -> anyhow::Result<(BasinPlan, BasinLakeGrade)> {
		let bounds = Bounds2::from_xz(-20_480.0, -20_480.0, 20_480.0, 20_480.0);
		let config = BasinPlanningConfig::default();
		let mut plan = BasinPlan::propose(bounds, seed, &config, |_| 400.0);
		plan.points.truncate(1);
		let root = plan.points[0].key;
		let center = plan.points[0].position;
		let group = plan.hydraulic_body_key() | GROUP_SLOT;
		let calls = std::cell::Cell::new(0);
		let grade = plan
			.survey_lake(root, group, 380.0, config.lake_radius, &|p| {
				calls.set(calls.get() + 1);
				400.0 + (p - center).dot(across).abs() * 0.1
			})
			.ok_or_else(|| anyhow::anyhow!("missing surveyed lake"))?;
		assert!(calls.get() <= 128);
		Ok((plan, grade))
	}

	#[test]
	fn lake_layout_tracks_valleys_and_varies_across_flat_sites() -> anyhow::Result<()> {
		let mut counts = BTreeSet::new();
		for seed in 0..16 {
			let (plan, grade) = fixture(seed, Vec2::ZERO)?;
			counts.insert(plan.points.len());
			let root = &plan.points[0];
			for arm in &plan.points[1..] {
				let distance = arm.position.distance(grade.center);
				assert!(distance < root.radii.min_element() + arm.radii.min_element());
				assert_ne!(arm.radii, root.radii);
				assert_ne!(arm.depth, root.depth);
				assert_ne!(arm.rotation, root.rotation);
				assert_eq!(arm.surface, root.surface);
			}
		}
		assert!(counts.len() >= 3, "uniform lobe count: {counts:?}");
		let (_, east) = fixture(42, Vec2::Y)?;
		let (_, north) = fixture(42, Vec2::X)?;
		assert!(Vec2::from_angle(east.rotation).x.abs() > 0.99);
		assert!(Vec2::from_angle(north.rotation).y.abs() > 0.99);
		Ok(())
	}

	#[test]
	fn small_custom_lakes_leave_a_grade_between_lake_and_spillway() -> anyhow::Result<()> {
		let (plan, grade) = fixture(42, Vec2::ZERO)?;
		let mouth = BasinPlanningConfig::MAX_CHANNEL_HALF_WIDTH + MOUTH_PAD;
		for radius in [64.0, 500.0, 2500.0] {
			let scale = radius / BasinPlanningConfig::default().lake_radius;
			let terminal_edge = BasinLakeGrade::spillway_distance(radius) - TERMINAL_RADIUS - mouth;
			for point in &plan.points {
				let reach = point.position.distance(grade.center) + point.radii.max_element();
				assert!(reach * scale + mouth < terminal_edge);
			}
		}
		Ok(())
	}

	#[test]
	fn lobe_depth_changes_its_floor_without_stacking_cuts() -> anyhow::Result<()> {
		let (mut plan, grade) = fixture(42, Vec2::ZERO)?;
		let floor = grade.modulation(&plan.points);
		let p = plan.points[1].position;
		let height = |floor: &LandformEnvelopeModulation| {
			floor.modify_elevation(grade.reference_height, p.x, p.y)
		};
		let deepest = plan.points.iter().map(|n| n.surface - n.depth).fold(f32::INFINITY, f32::min);
		assert!(height(&floor) >= deepest - 0.001);
		plan.points[1].depth += 30.0;
		let revised = grade.modulation(&plan.points);
		assert!(height(&revised) < height(&floor) - 4.0);
		let outside = p + Vec2::splat(10_000.0);
		assert_eq!(revised.modify_elevation(400.0, outside.x, outside.y), 400.0);
		Ok(())
	}
}
