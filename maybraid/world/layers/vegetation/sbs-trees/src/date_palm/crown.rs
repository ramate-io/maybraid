//! Stacked [`FrondCrownShape`] rings at the trunk tip (RFC palm crown).

use sbs_geometry::{ring_mix_u, DatePalmSbs, FrondCrownShape};

pub fn frond_shape_for_ring(
	geometry: &DatePalmSbs,
	ring: u32,
	foliage_seed: i32,
) -> FrondCrownShape {
	let h = geometry.height();
	let scale = geometry.frond_world_scale.max(1e-8);
	// Date rings descend from the trunk tip, opposite to Waialea.
	// Keep the longest fronds around the shoulders of the crown.
	let tier = 1.0 - ring_mix_u(ring, geometry.crown.ring_count);
	let length = h * (0.60 + 0.48 * tier * (1.0 - tier)) / scale;
	let width = h * 0.07 / scale;
	let downward_tilt = 0.50 - 0.34 * tier;
	let emission_lift = 0.25 + 0.84 * tier;
	let droop = length * (0.39 - 0.18 * tier);
	let arch_lift = length * (0.14 - 0.06 * tier);

	FrondCrownShape {
		frond_count: geometry.crown.fronds_per_ring,
		length,
		width,
		droop,
		arch_lift,
		twist: 0.66,
		leaflet_count: 16,
		spine_segments: 11,
		shoot_half_radius: 0.020,
		rachis_half_thickness: 0.007,
		leaflet_length_scale: 4.8,
		downward_tilt_radians: downward_tilt,
		outward_spread_radians: 0.62,
		emission_lift_radians: emission_lift,
		seed: foliage_seed.wrapping_add(ring as i32),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn droop_and_arch_scale_with_height() {
		let tall = DatePalmSbs::default();
		let mut unit = tall.clone();
		unit.scale.stalk_height = 1.0;
		let t = frond_shape_for_ring(&tall, 0, 0);
		let u = frond_shape_for_ring(&unit, 0, 0);
		assert!((t.droop / t.length - u.droop / u.length).abs() < 1e-4);
		assert!((t.arch_lift / t.length - u.arch_lift / u.length).abs() < 1e-4);
	}

	#[test]
	fn lower_rings_droop_more_than_upper() {
		let geometry = DatePalmSbs::default();
		let low = frond_shape_for_ring(&geometry, geometry.crown.ring_count - 1, 0);
		let high = frond_shape_for_ring(&geometry, 0, 0);
		assert!(low.droop > high.droop);
		assert!(
			low.droop / low.length > 0.24,
			"lower date fronds should weep, got {}",
			low.droop / low.length
		);
	}

	#[test]
	fn world_space_droop_ratio_ignores_frond_world_scale() {
		use crate::palm_tree::world_space_frond_shape;

		let show = DatePalmSbs::default();
		let mut grove = DatePalmSbs::default();
		grove.scale.stalk_height = 1.0;
		grove.frond_world_scale = 0.35 + 0.35 * 0.5;
		let bottom = show.crown.ring_count - 1;
		let s =
			world_space_frond_shape(frond_shape_for_ring(&show, bottom, 0), show.frond_world_scale);
		let g = world_space_frond_shape(
			frond_shape_for_ring(&grove, bottom, 0),
			grove.frond_world_scale,
		);
		assert!((s.droop / s.length - g.droop / g.length).abs() < 1e-4);
		assert!(
			g.droop / g.length > 0.35,
			"unit grove mesh should weep, got {}",
			g.droop / g.length
		);
	}
}
