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
	crown_sectors(lod) * 12
		+ match lod {
			0 => 264,
			1 => 72,
			_ => 48,
		}
}

pub fn crown_sectors(lod: u32) -> u32 {
	match lod {
		0 => 10,
		1 => 7,
		_ => 6,
	}
}

fn triangles(lod: u32) -> u32 {
	match lod {
		0 => 8,
		1 => 4,
		_ => 2,
	}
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

/// Lower pole of the solid body, shared by every detail band.
pub fn lower_attachment(_seed: u32, flattened: bool) -> Vec3 {
	Vec3::new(0.08, -0.35 * if flattened { 0.76 } else { 1.0 }, -0.05)
}

pub fn tuft_vertex(seed: u32, flattened: bool, lod: u32, index: u32) -> TuftVertex {
	crown_surface(seed, flattened, lod, index, 1.0, 1.0)
}

pub fn crown_surface(
	seed: u32,
	flattened: bool,
	lod: u32,
	index: u32,
	body_scale: f32,
	fan_width: f32,
) -> TuftVertex {
	if index >= tuft_vertex_count(lod) {
		return TuftVertex { position: Vec3::ZERO, normal: Vec3::Y, uv: Vec2::ZERO, group_id: 0 };
	}
	let sectors = crown_sectors(lod);
	let yaw = hash_u32_to_unit(seed ^ 0x9e37_79b9) * std::f32::consts::TAU;
	let mut position;
	let mut uv;
	let mut group = 0u32;
	let mut normal_origin = Vec3::ZERO;
	if index < sectors * 12 {
		let v = [0, 1, 2, 2, 1, 3, 2, 3, 4, 4, 3, 5][(index % 12) as usize];
		position = match v {
			0 => lower_attachment(seed, false),
			5 => Vec3::new(0.12 * yaw.cos(), 0.37, 0.12 * yaw.sin()),
			_ => {
				let upper = v >= 3;
				let spoke = (index / 12 + (v - 1) % 2) % sectors;
				let turn = (spoke as f32 + if upper { 0.46 } else { 0.0 }) / sectors as f32;
				let angle = yaw + turn * std::f32::consts::TAU;
				let vigor = hash_u32_to_unit(
					seed ^ spoke.wrapping_mul(747_796_405) ^ if upper { 12345 } else { 0 },
				);
				normal_origin.y = 0.13 * (0.5 - vigor);
				let radius = 0.312 + 0.122 * vigor;
				let height = if upper { 0.14 } else { -0.15 } + 0.155 * (vigor - 0.5);
				Vec3::new(angle.cos() * radius, height, angle.sin() * radius)
			}
		};
		if v != 0 {
			position *= body_scale;
		}
		uv = Vec2::new(0.0, position.y + 0.5);
	} else {
		let fringe = index - sectors * 12;
		let stride = if lod == 0 { 12 } else { 6 };
		group = 1 + fringe / stride;
		uv = parameter(if lod == 0 { 1 } else { 2 }, fringe % stride);
		uv.x *= fan_width;
		// The coarse band keeps all eight leaders. Smaller fans fork
		// from the same axes instead of occupying unrelated positions.
		let branch = (group - 1) % 8;
		let fork = ((group - 1) / 8) as usize;
		let vigor = hash_u32_to_unit(seed ^ branch.wrapping_mul(747_796_405));
		let angle = yaw + branch as f32 * 2.399963 + 0.44 * (vigor - 0.5);
		let radial = Vec3::new(angle.cos(), 0.0, angle.sin());
		let side = Vec3::new(-radial.z, 0.0, radial.x);
		let lift = [0.38, -0.32, 0.62, -0.49, 0.06, 0.77, -0.68, 0.23][branch as usize]
			+ 0.38 * (vigor - 0.5);
		let along = radial * (1.0 - 0.38 * lift.abs()) + Vec3::Y * lift;
		let handed = if branch.is_multiple_of(2) { 1.0 } else { -1.0 };
		let spread =
			side * [0.158, 0.125, 0.108][fork] + Vec3::Y * (handed * [0.079, -0.122, 0.069][fork]);
		let root = [0.238, 0.325, 0.373][fork];
		let reach = [0.385, 0.236, 0.195][fork] * (0.82 + 0.44 * vigor);
		let sweep =
			side * (handed * [0.05, -0.16, 0.132][fork]) + Vec3::Y * [0.0, 0.084, -0.10][fork];
		let arch = if lod == 0 && fringe.is_multiple_of(3) { 0.065 * handed } else { 0.0 };
		position = along * (root + uv.y * reach) + sweep * uv.y + spread * uv.x + Vec3::Y * arch;
		// Cup each bough around its own center for a shared patch of
		// light. The flanking sprays turn away at the tip.
		normal_origin = along * 0.20;
	}
	let squash = if flattened { 0.76 } else { 1.0 };
	let normal = ((position - normal_origin) * Vec3::new(1.0, 1.42 / squash, 1.0)).normalize();
	position.y *= squash;
	TuftVertex { position, normal, uv, group_id: group }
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
	let vigor = hash_u32_to_unit(seed ^ (spoke * 7919));
	let reach = 0.60 + 0.14 * vigor - tier as f32 * 0.14;
	let lift = 0.25 - 0.18 * vigor + tier as f32 * 0.06;
	let along = (radial * reach + Vec3::Y * lift).normalize();
	let facing = side.cross(along).normalize();
	let roll: f32 = if spoke % 2 == 0 { 0.52 } else { -0.52 };
	let across = side * roll.cos() + facing * roll.sin();
	let plane = facing * roll.cos() - side * roll.sin();
	let uv = parameter(lod, index % per_lobe);
	let t = uv.y;
	let arch = (t * std::f32::consts::PI).sin();
	let root = Vec3::Y * (-0.50 + tier as f32 * 0.38) + radial * 0.035;
	let width = (0.31 - tier as f32 * 0.047) * (1.0 - 0.39 * t);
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
				assert_eq!(conifer_tuft_vertex(seed, lod, 18 * count).position, Vec3::ZERO);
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
	fn bands_keep_the_lower_pole_and_reduce_fringe_without_moving_sprays() {
		for seed in [0, 17, 1337, u32::MAX] {
			for flattened in [false, true] {
				for (lod, sprays, stride) in [(0, 22, 12), (1, 12, 6), (2, 8, 6)] {
					assert_eq!(
						tuft_vertex(seed, flattened, lod, 0).position,
						lower_attachment(seed, flattened)
					);
					let start = crown_sectors(lod) * 12;
					assert_eq!(tuft_vertex_count(lod) - start, sprays * stride);
					for i in 0..sprays * stride {
						let v = tuft_vertex(seed, flattened, lod, start + i);
						let near = crown_sectors(0) * 12 + (i / stride) * 12;
						assert!((near..near + 12).any(|j| tuft_vertex(seed, flattened, 0, j) == v));
						assert_eq!(v.group_id, 1 + i / stride);
					}
				}
			}
		}
	}

	#[test]
	fn small_sprays_fork_from_their_persistent_leader() {
		let start = crown_sectors(0) * 12;
		for seed in 0..32 {
			for flattened in [false, true] {
				let point = |spray: u32, corner: u32| {
					tuft_vertex(seed, flattened, 0, start + spray * 12 + corner).position
				};
				for spray in 8..22 {
					let leader = spray % 8;
					// The first fan triangle contains the root and the
					// second ends at the tip. Test against the leader chord.
					let root = point(leader, 1);
					let axis = point(leader, 5) - root;
					let distance = |p: Vec3| {
						let offset = p - root;
						let t = axis.dot(offset) / axis.length_squared();
						offset.distance(t.clamp(0.0, 1.0) * axis)
					};
					assert!(distance(point(spray, 1)) < 0.03);
					assert!(distance(point(spray, 5)) > 0.08);
				}
			}
		}
	}

	#[test]
	fn every_body_edge_has_one_reversed_neighbor() {
		for lod in 0..3 {
			let mut edges = Vec::new();
			for i in (0..crown_sectors(lod) * 12).step_by(3) {
				let v = |j| tuft_vertex(17, false, lod, i + j).position;
				edges.extend([(v(0), v(1)), (v(1), v(2)), (v(2), v(0))]);
			}
			for &(a, b) in &edges {
				assert_ne!(a, b);
				assert_eq!(edges.iter().filter(|&&e| e == (b, a)).count(), 1);
			}
		}
	}

	#[test]
	fn summed_projected_triangle_area_stays_below_half_the_crossing_fans() {
		// Baseline means over 128 seeds and three orthographic projections
		// of each unflattened crown. Sum both sides before depth or cutout.
		for (lod, baseline) in [(0, 2.895), (1, 2.273), (2, 2.268)] {
			let mut area = 0.0;
			for seed in 0..128 {
				for i in (0..tuft_vertex_count(lod)).step_by(3) {
					let v = |j| tuft_vertex(seed, false, lod, i + j).position;
					area += (v(1) - v(0)).cross(v(2) - v(0)).abs().element_sum() * 0.5;
				}
			}
			assert!(area / (128.0 * 3.0) < 0.5 * baseline);
		}
	}

	#[test]
	fn inset_crown_preserves_attachment_and_reduces_projected_work() {
		for lod in 0..3 {
			let mut original = 0.;
			let mut inset = 0.;
			for seed in 0..128 {
				for flat in [false, true] {
					let core = |i| crown_surface(seed, flat, lod, i, 0.84, 0.80).position;
					assert_eq!(core(0), lower_attachment(seed, flat));
					for i in (0..tuft_vertex_count(lod)).step_by(3) {
						let area =
							|a: Vec3, b: Vec3, c: Vec3| (b - a).cross(c - a).abs().element_sum();
						let v = |j| tuft_vertex(seed, flat, lod, i + j).position;
						original += area(v(0), v(1), v(2));
						inset += area(core(i), core(i + 1), core(i + 2));
					}
				}
			}
			eprintln!("band {lod} inset projected area ratio {}", inset / original);
			assert!(inset < 0.85 * original);
		}
	}

	const PROJECTION_GRID: usize = 32;

	fn projected_occupancy(
		vertices: &[TuftVertex],
		plane: usize,
		half_extent: Vec2,
		seed: u32,
		lod: u32,
	) -> Vec<bool> {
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
				triangles.iter().enumerate().any(|(i, [a, b, c])| {
					let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
					let signs = [
						cross(*b - *a, point - *a),
						cross(*c - *b, point - *b),
						cross(*a - *c, point - *c),
					];
					if !signs.iter().all(|s| *s > 0.0) && !signs.iter().all(|s| *s < 0.0) {
						return false;
					}
					// Interpolate the same fan UV and pre-wind coordinates as
					// an orthographic render. Geometry alone can hide a broken mask.
					let area = signs.iter().sum::<f32>();
					let v = &vertices[3 * i..3 * i + 3];
					let uv = (v[0].uv * signs[1] + v[1].uv * signs[2] + v[2].uv * signs[0]) / area;
					let p = (v[0].position * signs[1]
						+ v[1].position * signs[2]
						+ v[2].position * signs[0])
						/ area;
					let regional = Vec2::new(p.x - 0.63 * p.z, p.y + 0.28 * p.x) * 3.0;
					let phase =
						hash_u32_to_unit(seed.wrapping_add(v[0].group_id * 131) ^ 0xa076_1d65);
					if v[0].group_id == 0 {
						let normal = (v[0].normal * signs[1]
							+ v[1].normal * signs[2]
							+ v[2].normal * signs[0])
							.normalize();
						let facing = normal[[1, 2, 0][plane]].abs();
						let pixels = [110.0, 25.0, 8.0][lod as usize];
						return crate::wesl::canopy::crown_coverage(p, phase, facing, pixels)
							>= 0.0;
					}
					let detail = if lod == 0 { 1.0 } else { 0.0 };
					crate::wesl::canopy::brush_coverage(regional, uv, 8.0, phase, detail) >= 0.0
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
	fn painted_bodies_form_connected_crowns_with_open_edges_in_three_planes() {
		for seed in [0, 17, 1337, u32::MAX] {
			for flattened in [false, true] {
				for lod in 0..3 {
					let vertices: Vec<_> = (0..tuft_vertex_count(lod))
						.map(|index| tuft_vertex(seed, flattened, lod, index))
						.collect();
					for plane in 0..3 {
						// Measure the same local central region after the height squash.
						let height = if flattened && plane != 0 { 0.76 } else { 1.0 };
						let central = projected_occupancy(
							&vertices,
							plane,
							Vec2::new(0.32, 0.32 * height),
							seed,
							lod,
						);
						let filled = central.iter().filter(|filled| **filled).count();
						assert!(
							filled * 100 >= central.len() * 70,
							"shared interior must have majority coverage: seed={seed}, flat={flattened}, lod={lod}, plane={plane}, filled={filled}"
						);
						assert!(
							largest_component(&central) * 100 >= filled * 98,
							"crown must read as one mass rather than detached islands: seed={seed}, flat={flattened}, lod={lod}, plane={plane}"
						);
						let outer =
							projected_occupancy(&vertices, plane, Vec2::splat(0.65), seed, lod);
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
						assert!(
							edge_filled > 0 && edge_filled * 100 < edge_samples * 80,
							"outer sprays must retain irregular openings instead of a solid rectangular edge"
						);
					}
				}
			}
		}
	}
}
