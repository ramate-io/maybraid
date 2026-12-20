//! Behavioral CPU reference of `canopy.wesl`.
//!
//! Supply a common immutable frame and seed for every overlapping surface in a
//! canopy region. XY spans its gap plane; Z points through its depth. Density
//! intentionally ignores Z, so rear surfaces cannot refill front openings.
//! Region/frame selection and micro-leaf coverage belong to the caller.

use bevy::math::{Vec2, Vec3};

use crate::wesl::hash::{hash_u32_to_unit, value_noise_2};

/// Length scales and independent gap controls for two density levels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanopyFieldParams {
	/// Positive macro-region length in the caller's coordinate units.
	pub macro_scale: f32,
	/// Increasing this `[0,1]` threshold widens the large openings.
	pub macro_gap: f32,
	/// Positive length of the finer branching/tuft groups.
	pub tuft_scale: f32,
	/// Increasing this `[0,1]` threshold separates tuft groups further.
	pub tuft_gap: f32,
	/// Transition width in field-value units, independent of screen pixels.
	pub edge_softness: f32,
}

impl Default for CanopyFieldParams {
	fn default() -> Self {
		Self {
			macro_scale: 1.0,
			macro_gap: 0.44,
			tuft_scale: 0.24,
			tuft_gap: 0.25,
			edge_softness: 0.05,
		}
	}
}

/// All channels lie in `[0,1]`. Paint describes the same groups as density;
/// callers map it to their own palette rather than treating it as lighting.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanopyFieldSample {
	pub density: f32,
	pub macro_density: f32,
	pub tuft_density: f32,
	pub paint: f32,
}

impl CanopyFieldParams {
	/// Evaluate without camera/time, primitive identity, or screen-space inputs.
	pub fn sample(self, rest: Vec3, seed: u32) -> CanopyFieldSample {
		let tau = std::f32::consts::TAU;
		let phase = Vec3::new(
			hash_u32_to_unit(seed ^ 0x7feb352d),
			hash_u32_to_unit(seed ^ 0x85ebca6b),
			hash_u32_to_unit(seed ^ 0x27d4eb2d),
		) * 64.0;
		let plane = Vec2::new(rest.x, rest.y);
		let macro_position = plane / self.macro_scale.abs().max(0.0001);
		let warp = value_noise_2(macro_position * 0.57 + Vec2::new(phase.x, phase.y)) * 2.0 - 1.0;
		let macro_signal = value_noise_2(
			macro_position + Vec2::new(warp * 0.42, -warp * 0.27) + Vec2::new(phase.y, phase.z),
		);
		let tuft = plane / self.tuft_scale.abs().max(0.0001) * tau;
		let tuft_group =
			value_noise_2(tuft * Vec2::new(0.0557, 0.0350) + Vec2::new(phase.z, phase.x));
		let along_a = (tuft.x + 0.55 * (tuft.y * 0.41 + phase.y).sin() + phase.x).sin().abs();
		let along_b = (tuft.x * 0.48 + tuft.y * 0.78 + phase.z).sin().abs();
		let tuft_signal = (1.0 - along_a.min(along_b)) * (0.64 + 0.36 * tuft_group);
		let edge = self.edge_softness.abs().max(0.001);
		let macro_gap = self.macro_gap.clamp(0.0, 1.0);
		let tuft_gap = self.tuft_gap.clamp(0.0, 1.0);
		let macro_density = smoothstep(macro_gap - edge, macro_gap + edge, macro_signal);
		let tuft_density = smoothstep(tuft_gap - edge, tuft_gap + edge, tuft_signal);
		let group = 0.70 * macro_signal + 0.30 * tuft_group;
		CanopyFieldSample {
			density: macro_density * tuft_density,
			macro_density,
			tuft_density,
			paint: smoothstep(0.22, 0.80, group),
		}
	}
}

/// Keep an attachment region filled while preserving the field outside it.
///
/// `field_density` must be in `[0,1]`; `rest` is relative to the caller's local
/// attachment anchor. This optional support deliberately fills shared gaps near
/// that anchor and is not depth-invariant. The raw canopy field is unchanged.
pub fn canopy_supported_density(
	field_density: f32,
	rest: Vec3,
	inner_radius: f32,
	outer_radius: f32,
) -> f32 {
	let support =
		1.0 - smoothstep(inner_radius, (inner_radius + 0.001).max(outer_radius), rest.length());
	field_density.max(support)
}

fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
	let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
	t * t * (3.0 - 2.0 * t)
}

/// Mirror of canopy_brush. The two components are signed coverage and
/// pigment. This also supplies the immutable fan atlas at renderer startup.
pub fn brush_sample(regional: Vec2, uv: Vec2, scale: f32, phase: f32, detail: f32) -> Vec2 {
	let wash = value_noise_2(regional);
	let frequency = (scale * 0.68).clamp(2.8, 16.0);
	let stroke = Vec2::new(uv.x + 0.57 * uv.y, 1.36 * uv.y - 0.25 * uv.x) * frequency
		+ Vec2::splat(phase * 31.0);
	let pigment = value_noise_2(stroke);
	let q = Vec2::new(uv.x * if uv.x >= 0.0 { 1.0 } else { 1.16 }, uv.y * 2.0 - 1.0);
	let radius = q.length_squared() * (0.48 + 0.52 * smoothstep(0.08, 0.34, uv.y));
	let mut edge = 0.40 - radius + (wash - 0.5) * 0.44 + (pigment - 0.5) * 0.85;
	if detail > 0.0 && edge.abs() < 0.24 {
		let p = stroke * Vec2::new(4.3, 2.9) + Vec2::new(pigment, wash) * 1.8;
		let dab = p - p.floor() - Vec2::splat(0.5);
		let tip = dab.x * (1.0 + 0.85 * dab.y);
		edge += detail * (0.14 - 0.86 * (tip * tip + dab.y * dab.y)).clamp(-0.23, 0.14);
	}
	Vec2::new(edge, wash * 0.38 + pigment * 0.62)
}

#[cfg(test)]
pub(super) fn brush_coverage(regional: Vec2, uv: Vec2, scale: f32, phase: f32, detail: f32) -> f32 {
	brush_sample(regional, uv, scale, phase, detail).x
}

/// Mirror the normalized, repeating R8 texture and linear sampler in volume_wash.
#[cfg(test)]
fn filtered_volume(p: Vec3) -> f32 {
	let base = p.floor().as_ivec3();
	let f = p.fract_gl();
	let mut value = 0.0;
	for z in 0..2 {
		for y in 0..2 {
			for x in 0..2 {
				let corner = bevy::math::IVec3::new(x, y, z);
				let lattice = (base + corner).map(|i| (i + 24).rem_euclid(96) - 24);
				let sample = crate::wesl::hash::volume_lattice(lattice);
				let weight = Vec3::ONE - (corner.as_vec3() - f).abs();
				value += weight.x * weight.y * weight.z * (sample * 255.0).round() / 255.0;
			}
		}
	}
	(0.5 + 1.162 * (value - 0.5)).clamp(0.0, 1.0)
}

/// Signed silhouette coverage in crown_paint, used only by projection tests.
#[cfg(test)]
pub(super) fn crown_coverage(p: Vec3, phase: f32, facing: f32, pixels: f32) -> f32 {
	crown_sample(p, phase, facing, pixels, filtered_volume)
}

#[cfg(test)]
fn crown_sample(
	p: Vec3,
	phase: f32,
	facing: f32,
	pixels: f32,
	volume_noise: fn(Vec3) -> f32,
) -> f32 {
	let broad = smoothstep(6.0, 25.0, pixels);
	let fine = smoothstep(26.0, 95.0, pixels);
	let wash = volume_noise(p * 11.0 + Vec3::splat(phase * 31.0));
	let stroke = p * Vec3::new(32.0, 39.0, 31.0)
		+ Vec3::new(wash * 1.4, -1.2 * wash, 0.6 * wash)
		+ Vec3::splat(phase * 53.0);
	let dab = volume_noise(stroke);
	let stroke = stroke.truncate() + Vec2::new(0.67, -0.45) * stroke.z;
	let pigment = wash + (dab - wash) * (0.32 + fine * 0.20);
	let cell =
		(stroke * Vec2::new(1.2, 1.6) + Vec2::new(dab, wash) * 2.5).fract_gl() - Vec2::splat(0.5);
	let edge = (cell.x + 0.48 * cell.y).abs() + 2.6 * cell.y * cell.y;
	let tip = fine * (1.0 - smoothstep(0.14, 0.36, edge));
	let close = smoothstep(70.0, 235.0, pixels);
	let signed = facing * (0.58 - 0.27 * close)
		+ (pigment - 0.58) * 0.93
		+ (tip - 0.20 * fine) * 0.28
		+ close * (wash - 0.62) * 0.60;
	0.35 + broad * (signed - 0.35)
}

#[cfg(test)]
mod tests {
	use crate::wesl::canopy::{canopy_supported_density, CanopyFieldParams};
	use bevy::math::Vec3;

	#[test]
	fn filtered_paint_preserves_projected_crown_coverage() {
		use crate::wesl::hash::{hash_u32_to_unit as unit, volume_noise};
		// Sample the projected disc uniformly, from distant to screen-filling.
		const SAMPLES: u32 = 16384;
		for pixels in [8., 25., 75., 110., 235., 500.] {
			let mut delta = 0i32;
			for i in 0..SAMPLES {
				let phase = unit(3 * i);
				let r = unit(3 * i + 1).sqrt();
				let facing = (1.0 - r * r).sqrt();
				let (s, c) = (std::f32::consts::TAU * unit(3 * i + 2)).sin_cos();
				let p = Vec3::new(c * r, s * r, facing) * 0.45;
				let reference = super::crown_sample(p, phase, facing, pixels, volume_noise);
				let filtered = super::crown_coverage(p, phase, facing, pixels);
				delta += i32::from(filtered >= 0.) - i32::from(reference >= 0.);
			}
			assert!(
				delta.unsigned_abs() * 100 < SAMPLES,
				"{pixels}px coverage delta {delta}/{SAMPLES}"
			);
		}
	}

	fn region_points() -> impl Iterator<Item = Vec3> {
		(0..40).flat_map(|y| {
			(0..40).map(move |x| Vec3::new(x as f32 * 0.103 - 2.0, y as f32 * 0.103 - 2.0, 0.0))
		})
	}

	#[test]
	fn attachment_support_keeps_the_core_and_preserves_outer_gaps() {
		for field in [0.0, 0.2, 0.6, 1.0] {
			assert_eq!(canopy_supported_density(field, Vec3::ZERO, 0.22, 0.62), 1.0);
			assert_eq!(canopy_supported_density(field, Vec3::X * 0.20, 0.22, 0.62), 1.0);
			for direction in [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::Z] {
				assert_eq!(canopy_supported_density(field, direction * 0.70, 0.22, 0.62), field);
			}
		}
	}

	#[test]
	fn attachment_support_fades_monotonically_without_removing_coverage() {
		for field in [0.0, 0.2, 0.6, 1.0] {
			for outer in [0.20, 0.22, 0.62] {
				let mut previous = 1.0;
				for step in 0..=1000 {
					let rest = Vec3::Z * (step as f32 * 0.001);
					let density = canopy_supported_density(field, rest, 0.22, outer);
					assert!((field..=1.0).contains(&density));
					assert!(density <= previous);
					previous = density;
				}
				assert_eq!(previous, field);
			}
		}
	}

	#[test]
	fn regions_contain_large_voids_and_dense_tufts() {
		let params = CanopyFieldParams::default();
		let mut large_voids = 0;
		let mut dense_tufts = 0;
		for p in region_points() {
			let s = params.sample(p, 31);
			for channel in [s.density, s.macro_density, s.tuft_density, s.paint] {
				assert!((0.0..=1.0).contains(&channel));
			}
			assert!(s.density <= s.macro_density && s.density <= s.tuft_density);
			large_voids += usize::from(s.macro_density == 0.0);
			dense_tufts += usize::from(s.density > 0.85);
		}
		assert!((160..1120).contains(&large_voids));
		assert!(dense_tufts > 160);
	}

	#[test]
	fn rear_layers_cannot_refill_shared_openings() {
		let params = CanopyFieldParams::default();
		for p in region_points() {
			let front = params.sample(p, 7);
			for depth in [-1000.0, -0.5, 0.5, 1000.0] {
				assert_eq!(front, params.sample(p + Vec3::Z * depth, 7));
			}
		}
	}

	#[test]
	fn large_openings_contain_connected_neighborhoods() {
		let params = CanopyFieldParams::default();
		let offsets = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y];
		let connected = region_points()
			.filter(|&p| {
				params.sample(p, 31).macro_density == 0.0
					&& offsets.iter().all(|&d| params.sample(p + d * 0.08, 31).macro_density == 0.0)
			})
			.count();
		assert!(connected > 60);
	}

	#[test]
	fn increasing_gaps_never_adds_coverage() {
		let dense = CanopyFieldParams::default();
		let sparse = CanopyFieldParams { macro_gap: 0.62, tuft_gap: 0.45, ..dense };
		for p in region_points() {
			assert!(sparse.sample(p, 19).density <= dense.sample(p, 19).density);
		}
	}

	#[test]
	fn fields_are_seeded_and_locally_correlated() {
		let params = CanopyFieldParams::default();
		let mut nearby = 0.0;
		let mut distant = 0.0;
		let mut different_seed = 0.0;
		let mut nearby_paint = 0.0;
		let mut distant_paint = 0.0;
		for p in region_points() {
			let a = params.sample(p, 11);
			let b = params.sample(p + Vec3::new(0.001, 0.001, 0.0), 11);
			let c = params.sample(p + Vec3::new(0.37, 0.29, 0.0), 11);
			nearby += (a.density - b.density).abs();
			distant += (a.density - c.density).abs();
			different_seed += (a.density - params.sample(p, 12).density).abs();
			nearby_paint += (a.paint - b.paint).abs();
			distant_paint += (a.paint - c.paint).abs();
		}
		assert!(nearby < distant * 0.15);
		assert!(nearby_paint < distant_paint * 0.10);
		assert!(different_seed > 160.0);
	}

	#[test]
	fn paint_follows_the_same_large_groups_as_density() {
		let params = CanopyFieldParams::default();
		let mut filled = (0.0, 0usize);
		let mut gaps = (0.0, 0usize);
		for p in region_points() {
			let sample = params.sample(p, 31);
			if sample.macro_density > 0.95 {
				filled.0 += sample.paint;
				filled.1 += 1;
			} else if sample.macro_density < 0.05 {
				gaps.0 += sample.paint;
				gaps.1 += 1;
			}
		}
		assert!(filled.1 > 100 && gaps.1 > 100);
		assert!(filled.0 / filled.1 as f32 > gaps.0 / gaps.1 as f32 + 0.15);
	}

	#[test]
	fn rescaling_coordinates_and_lengths_preserves_the_field() {
		let params = CanopyFieldParams::default();
		let scaled = CanopyFieldParams {
			macro_scale: params.macro_scale * 8.0,
			tuft_scale: params.tuft_scale * 8.0,
			..params
		};
		for p in region_points() {
			assert_eq!(params.sample(p, 23), scaled.sample(p * 8.0, 23));
		}
	}
}
