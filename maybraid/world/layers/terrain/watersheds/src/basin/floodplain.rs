//! Broad excavation follows the valley axis. Survey each side independently
//! so a wall on one bank leaves room for a meadow on the opposite bank.

use crate::basin::BasinReach;
use bevy_math::Vec2;
use procedural_common::{SeededHash, Smoothstep01};
use terrain_stamps::{
	GradingShoulder, PolylineCrossSection, PolylineRegion, Region2D,
	RegionPolylineGradingModulation,
};

// Floor widths are multiples of channel half-width. Reserve both the widest
// possible floor and enough space beyond it for the cut to meet native ground.
const PROTECTED_WIDTH: f32 = 1.6;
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
const RELIEF_LIMITS: Vec2 = Vec2::new(-8.0, 24.0);

impl BasinReach {
	pub(super) fn reserve_valley(&mut self, available: f32, relief: f32, allocation_size: f32) {
		self.valley_half_width = (self.channel_half_width * MEADOW_WIDTH)
			.clamp(MIN_FLOOR_BUDGET, MAX_FLOOR_BUDGET)
			.min(available * FLOOR_SHARE_OF_ROOM);
		self.grade_falloff = (BASE_FALLOFF + relief * RUN_PER_METRE_OF_RELIEF)
			.min(allocation_size * MAX_FALLOFF_SHARE)
			.min((available - self.valley_half_width).max(1.0));
	}

	/// Shared immutable broad-valley recipe for local bank surveys and realization.
	pub fn valley_grading(&self) -> RegionPolylineGradingModulation {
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
		.with_retained_relief(self.valley_reference.clone(), RETAINED_RELIEF, RELIEF_LIMITS)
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
				let meadow = Smoothstep01::eval(openness) * (1.0 - confinement);
				let direction = normal * side as f32;
				self.survey_shoulder(meadow, wall.max(confinement), |offset| {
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
		rise_at: impl Fn(f32) -> f32,
	) -> GradingShoulder {
		let protected = (self.channel_half_width * PROTECTED_WIDTH).min(self.valley_half_width);
		let desired = (self.channel_half_width
			* (GORGE_WIDTH + (MEADOW_WIDTH - GORGE_WIDTH) * meadow))
			.clamp(protected, self.valley_half_width);
		let step = desired / LATERAL_PROBES as f32;
		let mut width = desired;
		for probe in 1..=LATERAL_PROBES {
			let distance = step * probe as f32;
			let rise = rise_at(distance);
			if !rise.is_finite() || rise > WALL_RISE_ALLOWANCE + distance * OPEN_SLOPE {
				width = (distance - step).max(protected);
				break;
			}
		}
		let open = meadow * width / desired.max(1.0);
		let confinement = wall.max(1.0 - open);
		GradingShoulder {
			width,
			slope: OPEN_SLOPE + (WALL_SLOPE - OPEN_SLOPE) * confinement,
			relief_scale: 1.0 - (1.0 - MEADOW_RELIEF_SCALE) * open,
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::basin::BasinPointKey;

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
			assert_eq!(wall.width, reach.channel_half_width * PROTECTED_WIDTH);
			let grade = reach.valley_grading();
			let x = 600.0 * wall_sign;
			let floor = grade.modify_elevation(600.0, -x, 0.0);
			assert_eq!(floor, reach.valley_levels[0] + reach.valley_floor_clearance);
			assert!(grade.modify_elevation(610.0, -x, 0.0) - floor < 2.0);
			assert!(grade.modify_elevation(900.0, x, 0.0) > 700.0);
			assert_eq!(grade.modify_elevation(95.0, 0.0, 0.0), 95.0);
			let bound = reach.valley_half_width + reach.grade_falloff;
			assert_eq!(grade.modify_elevation(2_000.0, -wall_sign * bound, 0.0), 2_000.0);
		}
	}
}
