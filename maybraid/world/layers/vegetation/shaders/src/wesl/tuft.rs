//! CPU contract for `tuft.wesl`, used to verify bounds and persistent LOD landmarks.
//! The render path expands these surfaces exclusively on the GPU.

use bevy::math::{Vec2, Vec3};

use crate::wesl::hash::hash_u32_to_unit;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TuftVertex {
	pub position: Vec3,
	pub normal: Vec3,
	pub uv: Vec2,
	pub group_id: u32,
}

pub fn tuft_vertex_count(lod: u32) -> u32 {
	18 * triangles(lod) * 3
}

fn triangles(lod: u32) -> u32 {
	match lod {
		0 => 8,
		1 => 4,
		_ => 2,
	}
}

fn yaw(p: Vec3, angle: f32) -> Vec3 {
	let (sin, cos) = angle.sin_cos();
	Vec3::new(p.x * cos - p.z * sin, p.y, p.x * sin + p.z * cos)
}

fn parameter(lod: u32, index: u32) -> Vec2 {
	let perimeter = [
		Vec2::new(0.0, 0.0),
		Vec2::new(0.72, 0.20),
		Vec2::new(1.0, 0.48),
		Vec2::new(0.62, 0.79),
		Vec2::new(0.0, 1.0),
		Vec2::new(-0.58, 0.79),
		Vec2::new(-0.86, 0.48),
		Vec2::new(-0.64, 0.20),
	];
	if lod >= 2 {
		return perimeter[[0, 2, 4, 0, 4, 6][(index % 6) as usize]];
	}
	let corner = index % 3;
	if corner == 0 {
		return Vec2::new(0.0, 0.48);
	}
	let step = if lod == 1 { 2 } else { 1 };
	perimeter[((index / 3 * step + if corner == 2 { step } else { 0 }) % 8) as usize]
}

pub fn tuft_vertex(seed: u32, flattened: bool, lod: u32, index: u32) -> TuftVertex {
	let per_lobe = triangles(lod) * 3;
	let lobe = index / per_lobe;
	if lobe >= 18 {
		return TuftVertex { position: Vec3::ZERO, normal: Vec3::Y, uv: Vec2::ZERO, group_id: 0 };
	}
	let group = (lobe / 3) as usize;
	let child = (lobe % 3) as usize;
	let centers = [
		Vec3::new(-0.31, 0.16, -0.23),
		Vec3::new(0.28, 0.22, -0.18),
		Vec3::new(-0.08, -0.03, 0.30),
		Vec3::new(0.28, -0.20, 0.20),
		Vec3::new(-0.30, -0.24, 0.08),
		Vec3::new(0.0, 0.38, 0.04),
	];
	let axes = [
		Vec3::new(-0.86, 0.24, 0.34),
		Vec3::new(0.68, 0.31, -0.52),
		Vec3::new(0.48, -0.18, 0.86),
		Vec3::new(0.71, -0.28, 0.48),
		Vec3::new(-0.61, 0.15, -0.73),
		Vec3::new(-0.27, 0.15, -0.94),
	];
	let group_scale = [1.0, 0.87, 0.94, 0.78, 0.89, 0.74];
	let group_seed = seed ^ (group as u32).wrapping_mul(747_796_405);
	let axis = axes[group].normalize();
	let side = Vec3::Y.cross(axis).normalize();
	let along = (axis + side * [-0.66, 0.18, 0.79][child] + Vec3::Y * [0.23, -0.20, 0.08][child])
		.normalize();
	let base_across = along.cross(Vec3::Y).normalize();
	let base_facing = base_across.cross(along).normalize();
	let roll_seed = group_seed ^ (child as u32).wrapping_mul(2_891_336_453) ^ 0xa511_e9b3;
	let roll = [-0.85, 0.12, 0.95][child] + (hash_u32_to_unit(roll_seed) - 0.5) * 0.24;
	let across = base_across * roll.cos() + base_facing * roll.sin();
	let facing = base_facing * roll.cos() - base_across * roll.sin();
	let scale = group_scale[group] * [1.0, 0.86, 0.72][child];
	let root = centers[group]
		+ axis * (child as f32 * 0.065 - 0.055)
		+ side * if child == 1 { 0.025 } else { -0.035 };
	let length = (0.34 + 0.08 * hash_u32_to_unit(group_seed.wrapping_add(11))) * scale;
	let width = (0.18 + 0.04 * hash_u32_to_unit(group_seed.wrapping_add(29))) * scale;
	let uv = parameter(lod, index % per_lobe);
	let t = uv.y;
	let arch = (t * std::f32::consts::PI).sin();
	let camber = 0.075 * scale;
	let sweep = 0.026 * scale;
	let mut position = root
		+ along * (length * t)
		+ across * (uv.x * width + sweep * arch)
		+ facing * (camber * arch * (1.0 - 0.28 * uv.x * uv.x));
	let slope = camber * std::f32::consts::PI * (t * std::f32::consts::PI).cos() / length.max(0.01);
	let mut normal = (facing - along * slope - across * (uv.x * 0.12)).normalize();
	let angle = hash_u32_to_unit(seed ^ 0x9e37_79b9) * std::f32::consts::TAU;
	position = yaw(position * 1.18, angle);
	normal = yaw(normal, angle);
	let squash = if flattened { 0.76 } else { 1.0 };
	position.y *= squash;
	normal = Vec3::new(normal.x, normal.y / squash, normal.z).normalize();
	TuftVertex { position, normal, uv, group_id: group as u32 }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn tuft_bounds_normals_and_padding_fit_all_template_budgets() {
		for seed in 0..96 {
			for flattened in [false, true] {
				for (lod, budget) in [(0, 432), (1, 228), (2, 120)] {
					assert!(tuft_vertex_count(lod) <= budget);
					for index in 0..budget {
						let v = tuft_vertex(seed, flattened, lod, index);
						assert!(v.position.is_finite() && v.normal.is_finite());
						assert!(v.position.abs().cmple(Vec3::ONE).all());
						assert!((v.normal.length() - 1.0).abs() < 1e-5);
						if index >= tuft_vertex_count(lod) {
							assert_eq!(v.position, Vec3::ZERO);
						}
					}
				}
			}
		}
	}

	#[test]
	fn all_detail_bands_keep_the_same_eighteen_lobe_landmarks() {
		for seed in [0, 17, 1337, u32::MAX] {
			for lobe in 0..18 {
				let near: Vec<_> =
					(0..24).map(|i| tuft_vertex(seed, false, 0, lobe * 24 + i)).collect();
				for lod in [1, 2] {
					let count = triangles(lod) * 3;
					for i in 0..count {
						let v = tuft_vertex(seed, false, lod, lobe * count + i);
						assert!(near.iter().any(|n| n.position == v.position && n.uv == v.uv));
						assert_eq!(v.group_id, lobe / 3);
					}
				}
			}
		}
	}

	#[test]
	fn canopy_lobes_present_broad_surfaces_from_ground_level() {
		for seed in 0..32 {
			for flattened in [false, true] {
				let facing_sideways = (0..18)
					.filter(|lobe| {
						let normal = tuft_vertex(seed, flattened, 0, lobe * 24).normal;
						Vec2::new(normal.x, normal.z).length() > 0.5
					})
					.count();
				assert!(facing_sideways >= 8, "the crown must not become edge-on from below");
			}
		}
	}

	#[test]
	fn separated_groups_leave_large_open_channels_without_a_closed_core() {
		let vertices: Vec<_> = (0..432).map(|i| tuft_vertex(17, false, 0, i)).collect();
		for triangle in vertices.chunks_exact(3) {
			assert!(triangle.iter().all(|v| v.group_id == triangle[0].group_id));
		}
		let mut empty = 0;
		let mut total = 0;
		for z in 0..40 {
			for x in 0..40 {
				let point =
					Vec2::new((x as f32 + 0.5) / 40.0 - 0.5, (z as f32 + 0.5) / 40.0 - 0.5) * 0.9;
				let occupied = vertices.chunks_exact(3).any(|triangle| {
					let [a, b, c] =
						[triangle[0].position, triangle[1].position, triangle[2].position]
							.map(|v| Vec2::new(v.x, v.z));
					let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
					let signs =
						[cross(b - a, point - a), cross(c - b, point - b), cross(a - c, point - c)];
					signs.iter().all(|s| *s > 0.0) || signs.iter().all(|s| *s < 0.0)
				});
				empty += usize::from(!occupied);
				total += 1;
			}
		}
		assert!(empty > total / 3, "tufts must leave broad spatial channels, not a solid canopy");
		assert!(empty < total * 9 / 10, "the assembly must retain substantial foliage");
	}
}
