//! A giwa roof in three material passes. All dimensions are fractions of
//! the roof's total width, rise and depth. The shared eave line closes the
//! ceramic and timber skins even when their subdivision counts differ.

use bevy::{
	asset::RenderAssetUsages,
	mesh::{Indices, PrimitiveTopology},
	prelude::*,
};
use std::f32::consts::TAU;

const COURSES: usize = 10;
const EAVE: f32 = 0.484;
const RIDGE: f32 = 0.207;
const TILE: f32 = 0.039;
const SOFFIT: f32 = 0.099;

// On either long face the top edge lies along the ridge. At the ends it
// contracts to a point. Walk the rim from left to right facing each slope.
fn surface(face: usize, u: f32, t: f32) -> Vec3 {
	let long = face % 2 == 0;
	let tip = u.abs();
	let run = if long { RIDGE * (1. - t) + EAVE * t } else { EAVE * t };
	let hip = if long { EAVE * t } else { RIDGE * (1. - t) + EAVE * t };
	let bow = 0.019 * (1. - u * u) * t.powi(3);
	let along = u * run;
	let out = hip - bow;

	// Heavy clay sags between the beams. The sweeping edge rises fastest
	// near a corner, where the hip rafter carries the last several courses.
	let crest = if long { u.powi(4) } else { 1. };
	let rise = 0.16
		+ (0.683 + 0.042 * crest) * (1. - t).powf(1.82)
		+ (0.205 * tip.powi(3) + 0.046 * tip.powi(8)) * t.powf(2.6);
	match face {
		0 => vec3(along, rise, -out),
		1 => vec3(out, rise, along),
		2 => vec3(-along, rise, out),
		_ => vec3(-out, rise, -along),
	}
}

#[derive(Default)]
struct Roof {
	positions: Vec<[f32; 3]>,
	uv: Vec<[f32; 2]>,
	indices: Vec<u32>,
}

impl Roof {
	fn point(&mut self, p: Vec3, u: f32, v: f32) -> u32 {
		let index = self.positions.len() as u32;
		self.positions.push(p.to_array());
		self.uv.push([u, v]);
		index
	}

	// A single vertex at the peak of a triangular face prevents pinched
	// zero-area triangles. Corners belong to both planes for crisp hips.
	fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
		if a != b {
			self.indices.extend([a, b, c]);
		}
		self.indices.extend([c, d, a]);
	}

	fn deck(&mut self, face: usize, bays: usize, top: bool) {
		let steps = if top { COURSES } else { COURSES / 2 };
		let mut previous = Vec::new();
		for j in 0..=steps {
			let t = j as f32 / steps as f32;
			let mut row = Vec::with_capacity(bays + 1);
			for i in 0..=bays {
				if j == 0 && face % 2 == 1 && i > 0 {
					row.push(row[0]);
					continue;
				}
				let f = i as f32 / bays as f32;
				let mut p = surface(face, 2. * f - 1., t);
				if top {
					// Low relief where curved pans overlap. Keep all four
					// perimeter curves common to the adjoining strips.
					if i % 2 == 1 {
						p.y += 0.011 * t;
					}
					if j % 2 == 1 {
						p.y += 0.005;
					}
				} else {
					p.y -= SOFFIT;
				}
				row.push(self.point(p, f, t));
			}
			if j > 0 {
				for i in 0..bays {
					let (a, b, c, d) = (previous[i], previous[i + 1], row[i + 1], row[i]);
					if top {
						self.quad(a, b, c, d);
					} else {
						self.quad(b, a, d, c);
					}
				}
			}
			previous = row;
		}
		// Split the fascia from each slope to preserve a sharp drip edge.
		let mut last = None;
		for i in 0..=bays {
			let f = i as f32 / bays as f32;
			let p = surface(face, 2. * f - 1., 1.);
			let lip = if i % 2 == 1 { 0.011 } else { 0. };
			let (y0, y1) = if top { (lip, -TILE) } else { (-TILE, -SOFFIT) };
			let a = self.point(p + Vec3::Y * y0, f, 0.);
			let b = self.point(p + Vec3::Y * y1, f, 1.);
			if let Some((x, y)) = last {
				self.quad(x, a, b, y);
			}
			last = Some((a, b));
		}
	}

	/// Sweep a closed roll along a plan curve. The height and horizontal
	/// radius are independent because the entire roof is scaled by its rise.
	fn roll(&mut self, steps: usize, sides: usize, path: impl Fn(f32) -> (Vec3, f32, f32)) {
		let start = self.positions.len() as u32;
		let n = sides as u32;
		for j in 0..=steps {
			let t = j as f32 / steps as f32;
			let (p, w, h) = path(t);
			let tangent = path((t + 0.01).min(1.)).0 - path((t - 0.01).max(0.)).0;
			let cross = vec3(tangent.z, 0., -tangent.x).normalize();
			for k in 0..sides {
				let u = k as f32 / sides as f32;
				let (s, c) = (TAU * u).sin_cos();
				self.point(p + cross * (s * w) + Vec3::Y * (c * h), u, t);
			}
			if j > 0 {
				let base = start + (j as u32 - 1) * n;
				for k in 0..n {
					let a = base + k;
					let b = base + (k + 1) % n;
					self.quad(a, a + n, b + n, b);
				}
			}
		}
		let end = start + steps as u32 * n;
		for k in 1..n - 1 {
			self.indices
				.extend([start, start + k, start + k + 1, end, end + k + 1, end + k]);
		}
	}

	fn finish(self) -> Mesh {
		let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
		mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
		mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
		mesh.insert_indices(Indices::U32(self.indices));
		mesh.compute_smooth_normals();
		mesh
	}
}

pub(super) fn roof(part: u8) -> Mesh {
	let mut roof = Roof::default();
	for (face, bays) in [18, 14, 18, 14].into_iter().enumerate() {
		if part != 1 {
			roof.deck(face, bays, part == 0);
		} else {
			// The four diagonal maru turn up into raised corner finials.
			roof.roll(10, 8, |t| {
				let p = surface(face, 1., t) + Vec3::Y * (0.018 + 0.047 * t.powi(10));
				(p, 0.016 + 0.003 * t.powi(8), 0.068 + 0.017 * t.powi(8))
			});
		}
		if part == 0 {
			continue;
		}
		for i in (1..bays).step_by(2) {
			let u = 2. * i as f32 / bays as f32 - 1.;
			if part == 1 {
				roof.roll(5, 4, |t| {
					let p = surface(face, u, t) + Vec3::Y * (0.005 + 0.011 * t);
					(p, 0.006, 0.025)
				});
			} else {
				// Exposed round rafter tails finish just behind the drip.
				roof.roll(1, 4, |t| {
					let p = surface(face, u, 0.67 + 0.32 * t) - Vec3::Y * SOFFIT;
					(p, 0.014, 0.059)
				});
			}
		}
	}
	if part == 1 {
		roof.roll(10, 8, |t| {
			let u = 2. * t - 1.;
			let p = surface(0, u, 0.) + vec3(0.014 * u, 0.023 + 0.016 * u.powi(8), 0.);
			(p, 0.021, 0.076)
		});
	}
	roof.finish()
}
