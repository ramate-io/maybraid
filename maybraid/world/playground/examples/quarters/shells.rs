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
