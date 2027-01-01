//! Surfaces shared across instances. Perturb positions before computing
//! shading normals so the facets and the skyline describe the same rock.
use bevy::{
	asset::RenderAssetUsages,
	mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
	prelude::*,
};
use std::f32::consts::PI;

pub(super) fn shell(blade: bool) -> Mesh {
	let mut mesh = Sphere::new(1.).mesh().ico(4).expect("four icosphere subdivisions");
	if let Some(VertexAttributeValues::Float32x3(vertices)) =
		mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
	{
		for p in vertices {
			let [x, y, z] = *p;
			if blade {
				let waist = 0.88 - 0.49 * y + 0.08 * (6. * y).cos();
				*p = [x * waist + 0.48 * (1. + y).powi(2), y, z * waist];
			} else {
				let r = 1.
					+ 0.095 * (5. * x + 2. * y).sin() * (6. * z - 3. * x).cos()
					+ 0.045 * (12. * z + 7. * y).sin()
					+ 0.021 * (21. * x - 14. * z).cos();
				*p = [x * r, y * r, z * r];
			}
		}
	}
	mesh.compute_smooth_normals();
	mesh
}

pub(super) fn sail(rise: f32) -> Mesh {
	// Two independently wound skins give correct lighting under the awning.
	const N: u32 = 16;
	const W: u32 = 6;
	let mut vertices = Vec::new();
	let mut uv = Vec::new();
	let mut indices = Vec::new();
	for upper in [true, false] {
		let start = vertices.len() as u32;
		for j in 0..=N {
			let t = j as f32 / N as f32;
			for i in 0..=W {
				let u = i as f32 / W as f32;
				let drape = (t * PI).sin() * (0.94 + 0.06 * (u * 4. * PI).cos());
				vertices.push([(u - 0.5) * (1. - 0.13 * drape), rise * (t - 0.5) - drape, t - 0.5]);
				uv.push([u, t]);
				if i < W && j < N {
					let a = start + j * (W + 1) + i;
					let b = a + W + 1;
					indices.extend(if upper {
						[a, b, a + 1, b, b + 1, a + 1]
					} else {
						[a, a + 1, b, b, a + 1, b + 1]
					});
				}
			}
		}
	}
	let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
	mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vertices);
	mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
	mesh.insert_indices(Indices::U32(indices));
	mesh.compute_smooth_normals();
	mesh
}

/// The same irregular envelope works for crowns and window boxes. Bake
/// brighter new growth at the tips into one shared vertex colour field.
pub(super) fn crown() -> Mesh {
	let mut mesh = shell(false);
	if let Some(VertexAttributeValues::Float32x3(points)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
	{
		let colours: Vec<[f32; 4]> = points
			.iter()
			.map(|&[x, y, z]| {
				let tint =
					0.88 + 0.29 * y + 0.12 * (17. * x - 21. * z).sin() * (19. * y + 13. * x).cos();
				[tint * (1. + 0.19 * y), tint, tint * (1. - 0.17 * y), 1.]
			})
			.collect();
		mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
	}
	mesh
}

/// A single width pulled over a rail, with slack along the edge and
/// scallops between the weighted tips. Carry the dye over the fold.
pub(super) fn awning() -> Mesh {
	const N: u32 = 40;
	let mut points = Vec::new();
	let mut dye = Vec::new();
	let mut indices = Vec::new();
	for face in [true, false] {
		let start = points.len() as u32;
		for j in 0..=12 {
			for i in 0..=N {
				let u = i as f32 / N as f32;
				let t = j.min(8) as f32 / 8.;
				let drop = (j as f32 - 8.).max(0.) / 4.;
				let tuck = (u * 5. * PI).sin().abs();
				let slack = (u * PI).sin();
				let ripple = (u * 14. * PI + t * 0.9).sin();
				let x = (u - 0.5) * 4.03;
				let y = -0.52 * t
					- (t * PI).sin() * (0.17 + 0.11 * slack + 0.034 * ripple)
					- drop * (0.48 - 0.24 * tuck + 0.09 * slack);
				let z = -1.32 + 3.04 * t + drop * (0.052 * ripple + 0.04 * slack);
				points.push([x, y, z]);
				dye.push([u, t * 0.8 + drop * 0.2, 1., 1.]);
				if i < N && j < 12 {
					let a = start + j * (N + 1) + i;
					let b = a + N + 1;
					indices.extend(if face {
						[a, b, a + 1, b, b + 1, a + 1]
					} else {
						[a, a + 1, b, b, a + 1, b + 1]
					});
				}
			}
		}
	}
	let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
	m.insert_attribute(Mesh::ATTRIBUTE_POSITION, points);
	m.insert_attribute(Mesh::ATTRIBUTE_COLOR, dye);
	m.insert_indices(Indices::U32(indices));
	m.compute_smooth_normals();
	m
}

/// Open mouths, rolled lips and slightly off-centre bellies. Wind the
/// return into the bowl so it remains visible when seen from above.
pub(super) fn ware(kind: urbanization_developments::quarters::Ware, n: u32) -> Mesh {
	use urbanization_developments::quarters::Ware::*;
	let profile: &[(f32, f32)] = match kind {
		Flask => &[
			(0.48, 0.),
			(0.55, 0.05),
			(0.93, 0.23),
			(1., 0.42),
			(0.89, 0.58),
			(0.44, 0.74),
			(0.27, 0.83),
			(0.28, 0.94),
			(0.41, 0.97),
			(0.39, 1.),
			(0.20, 1.),
			(0.16, 0.7),
			(0.01, 0.61),
		],
		Storage => &[
			(0.6, 0.),
			(0.67, 0.06),
			(0.98, 0.44),
			(1., 0.68),
			(0.86, 0.83),
			(0.56, 0.91),
			(0.64, 0.98),
			(0.6, 1.),
			(0.48, 1.),
			(0.43, 0.57),
			(0.01, 0.39),
		],
		Dish => &[
			(0.5, 0.),
			(0.59, 0.12),
			(0.65, 0.33),
			(0.91, 0.72),
			(1., 0.95),
			(0.94, 1.),
			(0.77, 0.65),
			(0.53, 0.34),
			(0.01, 0.29),
		],
		Spice => &[(1., 0.), (0.92, 0.18), (0.58, 0.46), (0.39, 0.74), (0.21, 0.94), (0.067, 1.)],
		Lamp => &[
			(0.14, 0.),
			(0.49, 0.08),
			(0.88, 0.21),
			(1., 0.32),
			(0.86, 0.49),
			(0.26, 0.93),
			(0.18, 1.),
		],
	};
	let mut points = Vec::new();
	let mut dye = Vec::new();
	let mut indices = Vec::new();
	for (j, &(r, y)) in profile.iter().enumerate() {
		for i in 0..n {
			let a = i as f32 * 2. * PI / n as f32;
			let (s, c) = a.sin_cos();
			let wave = (a * 3. + y * 2.).sin() + 0.41 * (a * 7. - y * 3.).cos();
			let (dr, dx, dy) = match kind {
				Spice => (0.095 * wave, 0.19 * y, 0.073 * wave * y),
				Lamp => (0., 0., 0.),
				_ => (0.025 * wave, 0.035 * y, 0.009 * wave * y),
			};
			dye.push(if kind == Lamp { [1.; 4] } else { [c, y, s, 1.] });
			points.push([r * (1. + dr) * c + dx, y + dy, r * (1. + dr) * s]);
			let a = j as u32 * n + i;
			let b = j as u32 * n + (i + 1) % n;
			if j + 1 < profile.len() {
				indices.extend([a, a + n, b, b, a + n, b + n]);
			}
			if i > 0 && i + 1 < n {
				let last = (profile.len() as u32 - 1) * n;
				if j == 0 {
					indices.extend([0, a, b]);
				}
				if j + 1 == profile.len() {
					indices.extend([last, b, a]);
				}
			}
		}
	}
	let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
	m.insert_attribute(Mesh::ATTRIBUTE_POSITION, points);
	m.insert_attribute(Mesh::ATTRIBUTE_COLOR, dye);
	m.insert_indices(Indices::U32(indices));
	m.compute_smooth_normals();
	m
}
