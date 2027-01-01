//! A single faceted charge mesh shared by inspection, inventory and play.
//! Dimensions are in diameters, with the grip centered on the fuse belt.
use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology, prelude::*};
use std::f32::consts::TAU;

// UV.x selects a finish in grenade_material.wesl. For the fuse windows,
// UV.y gives the fraction at which that window goes dark.
const IRON: [f32; 2] = [0., 0.];
const ENAMEL: [f32; 2] = [1., 0.];
const BRASS: [f32; 2] = [2., 0.];
const LAMP: [f32; 2] = [3., 0.];
const SECTORS: usize = 12;

#[derive(Default)]
struct Charge {
	points: Vec<[f32; 3]>,
	normals: Vec<[f32; 3]>,
	finishes: Vec<[f32; 2]>,
}

impl Charge {
	fn face(&mut self, [a, b, c, d]: [Vec3; 4], finish: [f32; 2]) {
		for [a, b, c] in [[a, b, c], [a, c, d]] {
			let Some(n) = (b - a).cross(c - a).try_normalize() else { continue };
			self.points.extend([a.to_array(), b.to_array(), c.to_array()]);
			self.normals.extend([n.to_array(); 3]);
			self.finishes.extend([finish; 3]);
		}
	}

	fn point(angle: f32, (radius, y): (f32, f32)) -> Vec3 {
		Vec3::new(angle.sin() * radius, y, angle.cos() * radius)
	}

	// Revolve a sequence of shoulders, lips and bevels around the grip.
	fn turn(&mut self, profile: &[(f32, f32)], finish: [f32; 2]) {
		for i in 0..2 * SECTORS {
			let a = i as f32 * TAU / (2 * SECTORS) as f32;
			let b = a + TAU / (2 * SECTORS) as f32;
			for pair in profile.windows(2) {
				self.face(
					[
						Self::point(a, pair[0]),
						Self::point(b, pair[0]),
						Self::point(b, pair[1]),
						Self::point(a, pair[1]),
					],
					finish,
				);
			}
		}
	}

	// Interlocking scales taper towards the poles. Each beveled edge
	// returns to the dark underbody, leaving deep channels between scales.
	fn scale(&mut self, angle: f32, profile: &[(f32, f32, f32)], finish: [f32; 2]) {
		let corners = |(r, y, w): (f32, f32, f32)| {
			[
				Self::point(angle - w, (r, y)),
				Self::point(angle + w, (r, y)),
				Self::point(angle + w, (r - 0.065, y)),
				Self::point(angle - w, (r - 0.065, y)),
			]
		};
		for pair in profile.windows(2) {
			let [l, r, ri, li] = corners(pair[0]);
			let [u, v, vi, ui] = corners(pair[1]);
			self.face([l, r, v, u], finish);
			self.face([li, l, u, ui], IRON);
			self.face([r, ri, vi, v], IRON);
		}
		let [l, r, ri, li] = corners(profile[0]);
		self.face([li, ri, r, l], IRON);
		let [l, r, ri, li] = corners(profile[profile.len() - 1]);
		self.face([l, r, ri, li], BRASS);
	}

	fn pull_ring(&mut self) {
		let across = Vec3::new(1., 0., -1.).normalize();
		let normal = across.cross(Vec3::Y);
		let center = across * -0.23 + Vec3::Y * 0.395;
		let point = |i: usize, j: usize| {
			let (s, c) = (i as f32 * TAU / 18.).sin_cos();
			let (v, u) = (j as f32 * TAU / 6.).sin_cos();
			center + (across * c + Vec3::Y * s) * (0.133 + 0.025 * u) + normal * (v * 0.025)
		};
		for i in 0..18 {
			for j in 0..6 {
				self.face(
					[point(i, j), point(i + 1, j), point(i + 1, j + 1), point(i, j + 1)],
					BRASS,
				);
			}
		}
	}
}

pub fn grenade_mesh() -> Mesh {
	let mut body = Charge::default();
	body.turn(
		&[
			(0., -0.46),
			(0.16, -0.46),
			(0.34, -0.31),
			(0.405, -0.14),
			(0.405, 0.06),
			(0.33, 0.216),
			(0.17, 0.31),
			(0.17, 0.38),
			(0., 0.38),
		],
		IRON,
	);
	for i in 0..SECTORS {
		let a = i as f32 * TAU / SECTORS as f32;
		body.scale(
			a,
			&[
				(0.18, -0.442, 0.18),
				(0.37, -0.318, 0.227),
				(0.454, -0.154, 0.246),
				(0.435, -0.128, 0.19),
			],
			ENAMEL,
		);
		body.scale(
			a,
			&[
				(0.435, 0.028, 0.19),
				(0.454, 0.054, 0.246),
				(0.368, 0.219, 0.227),
				(0.205, 0.298, 0.17),
			],
			ENAMEL,
		);
		// Repeat a six-window countdown on opposite sides of the charge.
		let window = [LAMP[0], (i % 6) as f32 / 6.];
		body.scale(a, &[(0.43, -0.091, 0.115), (0.43, -0.05, 0.22), (0.43, -0.009, 0.115)], window);
	}
	for y in [-0.114, 0.014] {
		body.turn(
			&[
				(0.4, y - 0.015),
				(0.462, y - 0.011),
				(0.47, y),
				(0.462, y + 0.011),
				(0.4, y + 0.015),
			],
			BRASS,
		);
	}
	body.turn(&[(0.13, -0.461), (0.183, -0.458), (0.206, -0.433), (0.19, -0.422)], BRASS);
	body.turn(&[(0.16, 0.28), (0.24, 0.295), (0.24, 0.323), (0.16, 0.34)], BRASS);
	body.turn(&[(0.17, 0.346), (0.18, 0.35), (0.18, 0.37), (0.17, 0.374)], LAMP);
	body.turn(&[(0.16, 0.37), (0.19, 0.384), (0.16, 0.413), (0.108, 0.413), (0.095, 0.38)], BRASS);
	body.turn(&[(0.1, 0.38), (0.097, 0.406), (0., 0.423)], LAMP);
	body.pull_ring();
	Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, body.points)
		.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, body.normals)
		.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, body.finishes)
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::mesh::VertexAttributeValues;

	#[test]
	fn both_sides_have_a_complete_clock_and_the_pull_ring_clears_the_cap() {
		let mesh = grenade_mesh();
		let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
		else {
			panic!("missing finishes")
		};
		let Some(VertexAttributeValues::Float32x3(points)) =
			mesh.attribute(Mesh::ATTRIBUTE_POSITION)
		else {
			panic!("missing shell")
		};
		assert_eq!(uv.len(), points.len());
		assert!(points.iter().all(|&p| Vec3::from(p).length() < 0.65));
		assert!(points.iter().any(|p| p[1] > 0.53));
		for tick in 0..6 {
			assert!(uv.iter().filter(|&&tag| tag == [3., tick as f32 / 6.]).count() >= 24);
		}
	}
}
