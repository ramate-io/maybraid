//! Stacked [`FrondCrownShape`] rings above the trunk tip (RFC Waialea crown).

use sbs_geometry::{ring_mix_u, FrondCrownShape, WaialeaPalmSbs};

pub fn frond_shape_for_ring(
	geometry: &WaialeaPalmSbs,
	ring: u32,
	foliage_seed: i32,
) -> FrondCrownShape {
	let h = geometry.height();
	let scale = geometry.frond_world_scale.max(1e-8);
	// Rings climb the arched trunk. Let the older leaves spread out
	// below a shorter, upright flush, even on a two-ring grove variant.
	let tier = ring_mix_u(ring, geometry.crown.ring_count);
	let length = h * (0.38 - 0.07 * tier) / scale;
	let width = h * 0.05 / scale;
	let downward_tilt = 0.43 - 0.30 * tier;
	let emission_lift = 0.24 + 0.72 * tier;
	let droop = length * (0.34 - 0.15 * tier);
	let arch_lift = length * (0.15 - 0.06 * tier);

	FrondCrownShape {
		frond_count: geometry.crown.fronds_per_ring,
		length,
		width,
		droop,
		arch_lift,
		twist: 0.66,
		leaflet_count: 14,
		spine_segments: 10,
		shoot_half_radius: 0.014,
		rachis_half_thickness: 0.005,
		leaflet_length_scale: 4.1,
		downward_tilt_radians: downward_tilt,
		outward_spread_radians: 0.46,
		emission_lift_radians: emission_lift,
		seed: foliage_seed.wrapping_add(ring as i32),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn droop_and_arch_scale_with_height() {
		let tall = WaialeaPalmSbs::default();
		let mut unit = tall.clone();
		unit.scale.stalk_height = 1.0;
		let t = frond_shape_for_ring(&tall, 0, 0);
		let u = frond_shape_for_ring(&unit, 0, 0);
		assert!((t.droop / t.length - u.droop / u.length).abs() < 1e-4);
		assert!((t.arch_lift / t.length - u.arch_lift / u.length).abs() < 1e-4);
		assert!((u.droop - t.droop / tall.height()).abs() < 1e-4);
	}
}
