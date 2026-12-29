//! Broad excavation follows the valley axis. Survey each side independently
//! so a wall on one bank leaves room for a meadow on the opposite bank.

use crate::basin::BasinReach;
use bevy_math::Vec2;
use procedural_common::{NoiseParams, NoiseType, SeededHash, Smoothstep01};
use terrain_stamps::{
	GradingShoulder, PolylineCrossSection, PolylineRegion, Region2D, RegionNoise,
	RegionPolylineGradingModulation,
};

// Floor widths are multiples of channel half-width. Reserve both the widest
// possible floor and enough space beyond it for the cut to meet native ground.
// Exposed rock can meet the channel. Its outer radius is a reservation,
// so allow for the local contraction of the wet cross-section.
// A narrow channel may wander on an older, broader valley floor.
const MIN_VALLEY_RADIUS_M: f32 = 18.0;
const ROCK_FLOOR: f32 = 0.9;
const SHELF_WIDTH: f32 = 1.6;
const ROCK_SLOPE: f32 = 2.0;
const FULL_EXPOSURE_SLOPE: f32 = 0.65;
const CLOSED_BANK: f32 = 0.4;
const GORGE_WIDTH: f32 = 2.5;
const MEADOW_WIDTH: f32 = 11.0;
const MIN_FLOOR_BUDGET: f32 = 180.0;
const MAX_FLOOR_BUDGET: f32 = 1_500.0;
const FLOOR_SHARE_OF_ROOM: f32 = 0.55;
const BASE_FALLOFF: f32 = 700.0;
const RUN_PER_METRE_OF_RELIEF: f32 = 5.0;
const MAX_FALLOFF_SHARE: f32 = 0.25;

// A steep hydraulic grade confines the channel. A deep incision alone only
// steepens the outer walls, leaving space for a low-gradient canyon meadow.
const GORGE_GRADE: f32 = 0.055;
const DEEP_INCISION: f32 = 360.0;
const OPEN_SLOPE: f32 = 0.12;
const WALL_SLOPE: f32 = 1.45;
const WALL_RISE_ALLOWANCE: f32 = 24.0;
const LATERAL_PROBES: usize = 3;
const APRON_SPAN: f32 = 2_800.0;
const NODE_BLEND: f32 = 120.0;
const RETAINED_RELIEF: f32 = 0.45;
const MEADOW_RELIEF_SCALE: f32 = 0.25;
const FULL_RELIEF_RADIUS_M: f32 = 100.0;
const MAX_FLOOR_AMPLITUDE_M: f32 = 18.0;
const MIN_RELIEF_SHARE: f32 = 0.08;
const RELIEF_LIMITS: Vec2 = Vec2::new(-8.0, 24.0);

impl BasinReach {
	// Model the older high-flow valley independently of the present wet
	// channel. Narrowing a trunk must not erase the wall at its tributaries.
	fn flood_radius(&self) -> f32 {
		const RADIUS_PER_KM: f32 = 4.5;
		let flood = self.contributing_area.max(0.0).sqrt() / 1000.0 * RADIUS_PER_KM;
		flood
			.clamp(MIN_VALLEY_RADIUS_M, super::BasinPlanningConfig::MAX_CHANNEL_HALF_WIDTH)
			.max(self.channel_half_width)
	}

	pub(super) fn reserve_valley(&mut self, available: f32, relief: f32, allocation_size: f32) {
		self.valley_half_width = (self.flood_radius() * MEADOW_WIDTH)
			.clamp(MIN_FLOOR_BUDGET, MAX_FLOOR_BUDGET)
			.min(available * FLOOR_SHARE_OF_ROOM);
		self.grade_falloff = (BASE_FALLOFF + relief * RUN_PER_METRE_OF_RELIEF)
			.min(allocation_size * MAX_FALLOFF_SHARE)
			.min((available - self.valley_half_width).max(1.0));
	}

	/// Realize the floor above the same support used by the hydraulic solver.
	pub fn valley_grading(&self) -> RegionPolylineGradingModulation {
		// Wide alluvial floors have more room for relief than creek bottoms.
		// Use world coordinates so the rolls continue across grade stations.
		const FLOOR_SCALE_M: f32 = 330.0;
		const FLOOR_OCTAVES: u32 = 2;
		const FLOOR_AMPLITUDE_PER_CLEARANCE: f32 = 2.2;
		const FLOOR_SALT: u32 = 0x65a8_7b39;
		let seed = (self.key ^ (self.key >> u32::BITS)) as u32;
		let floor = RegionNoise::from_params(NoiseParams {
			seed: (seed ^ FLOOR_SALT) as i32,
			frequency: FLOOR_SCALE_M.recip(),
			amplitude: (self.valley_floor_clearance * FLOOR_AMPLITUDE_PER_CLEARANCE)
				.min(MAX_FLOOR_AMPLITUDE_M),
			octaves: FLOOR_OCTAVES,
			noise_type: NoiseType::Perlin,
		});
		// Both flanks and the floor sample the same long patches, independent
		// of the spacing and direction of individual channel segments.
		const ROUGHNESS_SCALE_M: f32 = 1100.0;
		const ROUGHNESS_CONTRAST: f32 = 1.35;
		const ROUGHNESS_SALT: u32 = 0xa7db_254f;
		self.valley_support()
			.with_roughness(RegionNoise::from_seed(
				seed ^ ROUGHNESS_SALT,
				ROUGHNESS_SCALE_M.recip(),
				ROUGHNESS_CONTRAST,
			))
			.with_floor_relief(floor)
	}

	/// Floor relief and shoulder smoothing can only leave more ground in the cut.
	/// Fit tributaries to its lower bound so they never rely on a local rise.
	pub(super) fn valley_support(&self) -> RegionPolylineGradingModulation {
		// Break up long exposed faces on a rock scale independent of the
		// valley stations. Shallow meadow shoulders only receive a small
		// fraction of the wall displacement.
		const WALL_SCALE_M: f32 = 425.0;
		const WALL_WARP_M: f32 = 105.0;
		const WALL_OCTAVES: u32 = 4;
		let seed = (self.key ^ (self.key >> u32::BITS)) as u32;
		self.survey_grading().with_wall_noise(
			RegionNoise::from_params(NoiseParams {
				seed: seed as i32,
				frequency: WALL_SCALE_M.recip(),
				amplitude: WALL_WARP_M,
				octaves: WALL_OCTAVES,
				noise_type: NoiseType::Perlin,
			}),
			self.channel_half_width,
		)
	}

	/// Keep local floor and wall relief out of the broad route selection. Otherwise a
	/// single outcrop can flip the route across the valley. Later tributary
	/// fitting samples the actual, displaced wall of the receiving valley.
	pub(super) fn survey_grading(&self) -> RegionPolylineGradingModulation {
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
		.with_node_blend(NODE_BLEND)
		.with_cross_slope(self.valley_side_slope)
		.with_cross_sections(self.valley_half_width, &self.valley_sections)
		.with_retained_relief(
			self.valley_reference.clone(),
			RETAINED_RELIEF,
			RELIEF_LIMITS
				* (self.channel_half_width / FULL_RELIEF_RADIUS_M).clamp(MIN_RELIEF_SHARE, 1.0),
		)
		.depression_only()
	}

	/// At most six regional probes per station, with no fine terrain dependencies.
	pub(super) fn survey_floodplain(&mut self, height: &impl Fn(Vec2) -> f32) {
		self.valley_sections.clear();
		let seed = SeededHash::new((self.key ^ (self.key >> u32::BITS)) as u32);
		let mut distance = 0.0;
		for (i, &center) in self.valley_path.iter().enumerate() {
			let lo = i.saturating_sub(1);
			let hi = (i + 1).min(self.valley_path.len() - 1);
			distance += center.distance(self.valley_path[lo]);
			let span = self.valley_path[hi] - self.valley_path[lo];
			let normal = span.normalize_or_zero().perp();
			let grade =
				(self.valley_levels[hi] - self.valley_levels[lo]).abs() / span.length().max(1.0);
			let incision =
				self.valley_reference[i] - self.valley_levels[i] - self.valley_floor_clearance;
			let confinement = Smoothstep01::eval(grade / GORGE_GRADE);
			let wall = Smoothstep01::eval(incision / DEEP_INCISION);

			// Sample by metres along the valley, independent of vertex spacing.
			// Each flank gets its own slow variation even in uniform highlands.
			let station = distance / APRON_SPAN;
			let interval = station.floor() as i32;
			let bank = |side: i32| {
				let a = seed.unit_i32(interval, side);
				let b = seed.unit_i32(interval + 1, side);
				let openness = a + (b - a) * Smoothstep01::eval(station.fract());
				// A rapid can rule out a wide meadow without forcing
				// both sides to bare rock. Retain each flank's own
				// exposure even at the maximum hydraulic confinement.
				let open = Smoothstep01::eval(openness);
				let meadow = open * (1.0 - confinement);
				let exposed = wall.max(confinement) * Smoothstep01::eval(1.0 - open / CLOSED_BANK);
				let direction = normal * side as f32;
				self.survey_shoulder(meadow, wall.max(confinement), exposed, |offset| {
					height(center + direction * offset) - self.valley_reference[i]
				})
			};
			self.valley_sections
				.push(PolylineCrossSection { left: bank(1), right: bank(-1) });
		}
	}

	fn survey_shoulder(
		&self,
		meadow: f32,
		wall: f32,
		mut exposure: f32,
		rise_at: impl Fn(f32) -> f32,
	) -> GradingShoulder {
		let protected = (self.flood_radius() * SHELF_WIDTH).min(self.valley_half_width);
		let desired = (self.flood_radius() * (GORGE_WIDTH + (MEADOW_WIDTH - GORGE_WIDTH) * meadow))
			.clamp(protected, self.valley_half_width);
		let step = desired / LATERAL_PROBES as f32;
		let mut width = desired;
		for probe in 1..=LATERAL_PROBES {
			let distance = step * probe as f32;
			let rise = rise_at(distance);
			let allowance = WALL_RISE_ALLOWANCE + distance * OPEN_SLOPE;
			if !rise.is_finite() || rise > allowance {
				let near = 1.0 - Smoothstep01::eval((distance - step) / desired.max(1.0));
				if rise.is_finite() {
					let rock = Smoothstep01::eval(
						(rise - allowance) / (distance * FULL_EXPOSURE_SLOPE).max(1.0),
					);
					exposure = exposure.max(near * rock);
				}
				width = (distance - step).max(protected);
				break;
			}
		}
		// Preserve the surveyed rim as a lower bound. Move the slope's
		// foot inward instead of cutting a shelf in front of sound rock.
		let toe = (self.channel_half_width * ROCK_FLOOR).min(width);
		width += (toe - width) * exposure;
		let open = meadow * width / desired.max(1.0);
		let confinement = wall.max(1.0 - open);
		GradingShoulder {
			width,
			slope: OPEN_SLOPE
				+ (WALL_SLOPE - OPEN_SLOPE) * confinement
				+ (ROCK_SLOPE - WALL_SLOPE) * exposure,
			relief_scale: 1.0 - (1.0 - MEADOW_RELIEF_SCALE) * open,
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::basin::BasinPointKey;

	#[test]
	fn steep_water_does_not_force_two_identical_walls() {
		let mut reach = BasinReach::proposed(BasinPointKey(3), BasinPointKey(4), Vec::new());
		reach.channel_half_width = 50.0;
		for i in 0..16 {
			let distance = i as f32 * APRON_SPAN;
			reach.valley_path.push(Vec2::Y * distance);
			reach.valley_levels.push(-distance * 0.08);
			reach.valley_reference.push(600.0);
		}
		reach.reserve_valley(4_000.0, 600.0, 10_240.0);
		reach.survey_floodplain(&|_| 600.0);
		assert!(reach
			.valley_sections
			.iter()
			.any(|s| (s.left.width - s.right.width).abs() > reach.channel_half_width));
		assert!(reach
			.valley_sections
			.iter()
			.all(|s| s.left.width.max(s.right.width) <= GORGE_WIDTH * reach.channel_half_width));
	}

	#[test]
	fn a_flat_floodplain_has_rolling_terrain_across_survey_stations() {
		let mut reach = BasinReach::proposed(BasinPointKey(3), BasinPointKey(4), Vec::new());
		reach.channel_half_width = 60.0;
		// A short valley may be quiet or rough throughout. Sample a long
		// reach spanning several independent patches for both regimes.
		const LENGTH_KM: usize = 12;
		reach.valley_path = (0..=LENGTH_KM).map(|i| Vec2::X * (1000.0 * i as f32)).collect();
		reach.valley_levels = vec![100.0; LENGTH_KM + 1];
		reach.valley_reference = vec![500.0; LENGTH_KM + 1];
		reach.reserve_valley(4000.0, 400.0, 10240.0);
		reach.survey_floodplain(&|_| 500.0);
		let grade = reach.valley_grading();
		let datum = reach.valley_levels[0] + reach.valley_floor_clearance;
		let samples = 0..LENGTH_KM * 100;
		let mut roughness =
			samples.clone().map(|i| grade.roughness_at(Vec2::new(i as f32 * 10.0, 48.0)));
		assert!(roughness.clone().any(|r| r < 0.25));
		assert!(roughness.any(|r| r > 0.75));
		let at = |x| grade.modify_elevation(500.0, x, 48.0);
		let mut low = f32::MAX;
		let mut high = datum;
		for i in samples {
			let h = at(i as f32 * 10.0);
			low = low.min(h);
			high = high.max(h);
		}
		assert!(low >= datum && high - low > 3.0);
		assert!((at(999.99) - at(1000.01)).abs() < 0.02);
	}

	#[test]
	fn a_deep_canyon_can_open_on_either_or_both_banks() {
		let mut reach = BasinReach::proposed(BasinPointKey(3), BasinPointKey(4), Vec::new());
		reach.channel_half_width = 80.0;
		reach.valley_path = vec![Vec2::ZERO, Vec2::new(0.0, 3_000.0)];
		reach.valley_levels = vec![100.0, 99.0];
		reach.valley_reference = vec![600.0; 2];
		reach.reserve_valley(4_000.0, 500.0, 10_240.0);
		reach.survey_floodplain(&|_| 600.0);
		let open = reach.valley_sections[0];
		assert!(open.left.width > 700.0 && open.right.width > 700.0);
		for wall_sign in [-1.0, 1.0] {
			reach.survey_floodplain(&|p| if p.x * wall_sign > 0.0 { 900.0 } else { 600.0 });
			let section = reach.valley_sections[0];
			let (wall, meadow, original) = if wall_sign < 0.0 {
				(section.left, section.right, open.right)
			} else {
				(section.right, section.left, open.left)
			};
			assert_eq!(meadow, original, "a wall must only restrict its own bank");
			assert!((wall.width - reach.channel_half_width * ROCK_FLOOR).abs() < 0.001);
			let edge = wall_sign * reach.channel_half_width;
			assert!(reach.valley_grading().modify_elevation(900.0, edge, 0.0) > 140.0);
			let grade = reach.valley_grading();
			let x = 600.0 * wall_sign;
			let floor = grade.modify_elevation(600.0, -x, 0.0);
			let datum = reach.valley_levels[0] + reach.valley_floor_clearance;
			assert_eq!(reach.valley_support().modify_elevation(600.0, -x, 0.0), datum);
			assert!((datum..=datum + MAX_FLOOR_AMPLITUDE_M).contains(&floor));
			assert!(grade.modify_elevation(610.0, -x, 0.0) - floor < 2.0);
			assert!(grade.modify_elevation(900.0, x, 0.0) > 700.0);
			assert_eq!(grade.modify_elevation(95.0, 0.0, 0.0), 95.0);
			let bound = reach.valley_half_width + reach.grade_falloff;
			assert_eq!(grade.modify_elevation(2_000.0, -wall_sign * bound, 0.0), 2_000.0);
		}
	}
}
