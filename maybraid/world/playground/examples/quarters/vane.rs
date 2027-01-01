//! The two leaves of a solar aperture share three normalized meshes.
//! A curved sheet, its folded edge and the raised standing seams all
//! follow the same meridians, including on a short or tilted lantern.
use bevy::{
	asset::RenderAssetUsages,
	mesh::{Indices, PrimitiveTopology},
	prelude::*,
};
use urbanization_developments::quarters::VaneSkin;

const STEPS: usize = 24;
const WIDTH: usize = 40;
const THICKNESS: f32 = 0.064;

// u crosses the leaf. t runs from its seat on the drum to its tip.
// The recess halfway up the back draws the reflected sky into a thin line.
fn point(u: f32, t: f32, offset: f32) -> Vec3 {
	let theta = u * (1.455 - 1.34 * t.powf(1.52));
	let (s, c) = theta.sin_cos();
	let r = 1.0 - 0.42 * (t * 2.85).sin() + 0.17 * t * t + offset;
	vec3(c * r, t * (1.0 - 0.15 * theta * theta), s * r)
}

#[derive(Default)]
struct Strips {
	positions: Vec<[f32; 3]>,
	indices: Vec<u32>,
}

impl Strips {
	// Duplicate the perimeter on each turn of the sheet for a crisp fold.
	fn patch(&mut self, nx: usize, ny: usize, sample: impl Fn(f32, f32) -> Vec3) {
		let stride = nx as u32 + 1;
		for j in 0..=ny {
			for i in 0..=nx {
				let a = self.positions.len() as u32;
				self.positions
					.push(sample(i as f32 / nx as f32, j as f32 / ny as f32).to_array());
				if i < nx && j < ny {
					let b = a + stride;
					self.indices.extend([a, b, a + 1, a + 1, b, b + 1]);
				}
			}
		}
	}

	fn build(self) -> Mesh {
		let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
		mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0., 0.]; self.positions.len()]);
		mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
		mesh.insert_indices(Indices::U32(self.indices));
		mesh.compute_smooth_normals();
		mesh
	}
}

pub(super) fn leaf(skin: VaneSkin) -> Mesh {
	let mut sweep = Strips::default();
	match skin {
		VaneSkin::Back => sweep.patch(WIDTH, STEPS, |x, y| point(2. * x - 1., y, 0.)),
		VaneSkin::Lining => sweep.patch(WIDTH, STEPS, |x, y| point(1. - 2. * x, y, -THICKNESS)),
		VaneSkin::Fold => {
			sweep.patch(1, STEPS, |x, y| point(1., y, -THICKNESS * x));
			sweep.patch(1, STEPS, |x, y| point(-1., y, THICKNESS * (x - 1.)));
			sweep.patch(WIDTH, 1, |x, y| point(2. * x - 1., 1., -THICKNESS * y));
			sweep.patch(WIDTH, 1, |x, y| point(2. * x - 1., 0., THICKNESS * (y - 1.)));
			// Narrow, peaked folds turned out of the sheet. Seat the feet
			// just below the skin to hide chord error between meridians.
			for i in -4i32..=4 {
				let u = i as f32 / 4.;
				sweep.patch(2, STEPS, |x, y| {
					let half = if i.abs() == 4 { 0.034 } else { 0.012 };
					let center = u * (1. - half);
					point(center + half * (2. * x - 1.), y, 0.022 - 0.058 * (x - 0.5).abs())
				});
			}
		}
	}
	sweep.build()
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::mesh::VertexAttributeValues;

	#[test]
	fn leaves_have_opposing_skins_and_a_clear_throat() -> Result<(), &'static str> {
		for skin in [VaneSkin::Back, VaneSkin::Lining, VaneSkin::Fold] {
			let mesh = leaf(skin);
			let Some(VertexAttributeValues::Float32x3(p)) =
				mesh.attribute(Mesh::ATTRIBUTE_POSITION)
			else {
				return Err("missing positions");
			};
			let Some(VertexAttributeValues::Float32x3(n)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
			else {
				return Err("missing normals");
			};
			for (pos, normal) in p.iter().zip(n) {
				let a = Vec3::from(*pos);
				let b = Vec3::from(*normal);
				assert!(a.x > 0. && b.is_normalized());
				let dot = a.x * b.x + a.z * b.z;
				match skin {
					VaneSkin::Back => assert!(dot > 0.),
					VaneSkin::Lining => assert!(dot < 0.),
					VaneSkin::Fold => {}
				}
			}
		}
		Ok(())
	}
}
