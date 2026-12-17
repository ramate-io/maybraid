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

/// The center of the second lobe of the fourth group points down and
/// stays inside the protected portion of the tuft. Both detailed bands
/// use this same fan vertex. No ribbon or branch samples are retained.
pub fn lower_attachment(seed: u32, flattened: bool) -> Vec3 {
	let lobe = 3 * 3 + 1;
	tuft_vertex(seed, flattened, 0, lobe * triangles(0) * 3).position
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
	let root = centers[group] * 0.5
		+ axis * (child as f32 * 0.04 - 0.14)
		+ side * if child == 1 { 0.015 } else { -0.018 };
	let length = (0.60 + 0.10 * hash_u32_to_unit(group_seed.wrapping_add(11))) * scale;
	let width = (0.30 + 0.06 * hash_u32_to_unit(group_seed.wrapping_add(29))) * scale;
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
	normal = normal.lerp(facing, 0.42).normalize();
	let angle = hash_u32_to_unit(seed ^ 0x9e37_79b9) * std::f32::consts::TAU;
	position = yaw(position * 1.18, angle);
	normal = yaw(normal, angle);
	let squash = if flattened { 0.76 } else { 1.0 };
	position.y *= squash;
	normal = Vec3::new(normal.x, normal.y / squash, normal.z).normalize();
	TuftVertex { position, normal, uv, group_id: group as u32 }
}

/// CPU reference for the GPU-only branch-aligned conifer spray assembly.
pub fn conifer_tuft_vertex(seed: u32, lod: u32, index: u32) -> TuftVertex {
	let per_lobe = triangles(lod) * 3;
	let lobe = index / per_lobe;
	if lobe >= 18 {
		return TuftVertex { position: Vec3::ZERO, normal: Vec3::Y, uv: Vec2::ZERO, group_id: 0 };
	}
	let tier = lobe / 6;
	let spoke = lobe % 6;
	let angle = spoke as f32 * 1.04719755
		+ tier as f32 * 0.43
		+ hash_u32_to_unit(seed) * std::f32::consts::TAU;
	let radial = Vec3::new(angle.cos(), 0.0, angle.sin());
	let side = Vec3::new(-angle.sin(), 0.0, angle.cos());
	let reach = 0.66 - tier as f32 * 0.15;
	let lift = 0.20 + tier as f32 * 0.04;
	let along = (radial * reach + Vec3::Y * lift).normalize();
	let facing = side.cross(along).normalize();
	let roll: f32 = if spoke % 2 == 0 { 0.52 } else { -0.52 };
	let across = side * roll.cos() + facing * roll.sin();
	let plane = facing * roll.cos() - side * roll.sin();
	let uv = parameter(lod, index % per_lobe);
	let t = uv.y;
	let arch = (t * std::f32::consts::PI).sin();
	let root = Vec3::Y * (-0.50 + tier as f32 * 0.38) + radial * 0.035;
	let width = (0.20 - tier as f32 * 0.03) * (1.0 - 0.45 * t);
	let position = root
		+ radial * (reach * t)
		+ Vec3::Y * (lift * t)
		+ across * (uv.x * width)
		+ plane * (0.055 * arch);
	let normal =
		(plane - along * (0.12 * (t * std::f32::consts::PI).cos()) - across * (uv.x * 0.08))
			.normalize();
	TuftVertex { position, normal, uv, group_id: spoke }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn conifer_tiers_keep_volume_taper_and_landmarks_in_every_band() {
		for seed in [0, 17, 1337, u32::MAX] {
			for lod in 0..3 {
				let count = triangles(lod) * 3;
				let mut tips = [Vec3::ZERO; 3];
				for lobe in 0..18 {
					let near: Vec<_> =
						(0..24).map(|i| conifer_tuft_vertex(seed, 0, lobe * 24 + i)).collect();
					for i in 0..count {
						let v = conifer_tuft_vertex(seed, lod, lobe * count + i);
						assert!(v.position.is_finite() && v.normal.is_finite());
						assert!(v.position.abs().cmple(Vec3::ONE).all());
						assert!((v.normal.length() - 1.0).abs() < 1e-5);
						assert!(near.iter().any(|n| n.position == v.position && n.uv == v.uv));
						if lobe % 6 == 0 && v.uv.y == 1.0 {
							tips[(lobe / 6) as usize] = v.position;
						}
					}
				}
				let radius = |v: Vec3| Vec2::new(v.x, v.z).length();
				assert!(radius(tips[0]) > radius(tips[1]) + 0.1);
				assert!(radius(tips[1]) > radius(tips[2]) + 0.1);
				assert!(tips[2].y - tips[0].y > 0.7, "tiers must not collapse into a disk");
				assert_eq!(
					conifer_tuft_vertex(seed, lod, tuft_vertex_count(lod)).position,
					Vec3::ZERO
				);
			}
		}
	}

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

	const PROJECTION_GRID: usize = 32;

	fn projected_occupancy(vertices: &[TuftVertex], plane: usize, half_extent: f32) -> Vec<bool> {
		let project = |p: Vec3| match plane {
			0 => Vec2::new(p.x, p.z),
			1 => Vec2::new(p.x, p.y),
			_ => Vec2::new(p.z, p.y),
		};
		let triangles: Vec<_> = vertices
			.chunks_exact(3)
			.map(|triangle| {
				[
					project(triangle[0].position),
					project(triangle[1].position),
					project(triangle[2].position),
				]
			})
			.collect();
		(0..PROJECTION_GRID * PROJECTION_GRID)
			.map(|cell| {
				let point = (Vec2::new(
					(cell % PROJECTION_GRID) as f32 + 0.5,
					(cell / PROJECTION_GRID) as f32 + 0.5,
				) / PROJECTION_GRID as f32
					- Vec2::splat(0.5))
					* half_extent * 2.0;
				triangles.iter().any(|[a, b, c]| {
					let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
					let signs = [
						cross(*b - *a, point - *a),
						cross(*c - *b, point - *b),
						cross(*a - *c, point - *c),
					];
					signs.iter().all(|s| *s > 0.0) || signs.iter().all(|s| *s < 0.0)
				})
			})
			.collect()
	}

	fn largest_component(occupied: &[bool]) -> usize {
		let mut unseen = occupied.to_vec();
		let mut largest = 0;
		for first in 0..unseen.len() {
			if !unseen[first] {
				continue;
			}
			unseen[first] = false;
			let mut pending = vec![first];
			let mut count = 0;
			while let Some(cell) = pending.pop() {
				count += 1;
				let x = cell % PROJECTION_GRID;
				let y = cell / PROJECTION_GRID;
				for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
					let nx = x as i32 + dx;
					let ny = y as i32 + dy;
					if nx < 0
						|| ny < 0 || nx >= PROJECTION_GRID as i32
						|| ny >= PROJECTION_GRID as i32
					{
						continue;
					}
					let next = ny as usize * PROJECTION_GRID + nx as usize;
					if unseen[next] {
						unseen[next] = false;
						pending.push(next);
					}
				}
			}
			largest = largest.max(count);
		}
		largest
	}

	#[test]
	fn overlapping_fans_form_connected_crowns_with_open_edges_in_three_planes() {
		for seed in [0, 17, 1337, u32::MAX] {
			for flattened in [false, true] {
				for lod in 0..3 {
					let vertices: Vec<_> = (0..tuft_vertex_count(lod))
						.map(|index| tuft_vertex(seed, flattened, lod, index))
						.collect();
					for plane in 0..3 {
						let central = projected_occupancy(&vertices, plane, 0.32);
						let filled = central.iter().filter(|filled| **filled).count();
						assert!(filled*100>=central.len()*55,
							"shared interior must have majority coverage: seed={seed}, flat={flattened}, lod={lod}, plane={plane}, filled={filled}");
						assert!(largest_component(&central)*100>=filled*95,
							"crown must read as one mass rather than detached islands: seed={seed}, flat={flattened}, lod={lod}, plane={plane}");
						let outer = projected_occupancy(&vertices, plane, 0.65);
						let mut edge_samples = 0;
						let mut edge_filled = 0;
						for (cell, filled) in outer.iter().enumerate() {
							let point = (Vec2::new(
								(cell % PROJECTION_GRID) as f32 + 0.5,
								(cell / PROJECTION_GRID) as f32 + 0.5,
							) / PROJECTION_GRID as f32
								- Vec2::splat(0.5)) * 1.3;
							if point.abs().max_element() > 0.35 {
								edge_samples += 1;
								edge_filled += usize::from(*filled);
							}
						}
						assert!(edge_filled>0 && edge_filled*100<edge_samples*80,
							"outer fans must retain irregular openings instead of a solid rectangular edge");
					}
				}
			}
		}
	}
}
