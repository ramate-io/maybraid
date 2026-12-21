//! Structural envelope of stone.wesl. Only evaluated for physics or a
//! candidate query hit. The GPU still builds every triangle and loose chip.
use super::{Block, Recipe};
use avian3d::parry::shape::SharedShape;
use bevy::prelude::*;
use vegetation_shaders::wesl::hash::hash_u32_to_unit;

impl Block {
	/// Exact integer carried by the f32 seed channel in the GPU descriptor.
	pub(super) fn profile_seed(self) -> u32 {
		self.id.seed() >> 8
	}

	/// The three chipped octagons and the single point closing the table.
	fn profile(self) -> [Vec3; 25] {
		let seed = self.profile_seed();
		let lean = hash_u32_to_unit(seed ^ 1741) - 0.5;
		let kind = self.id.recipe;
		let worn = matches!(kind, Recipe::Stone | Recipe::Shore | Recipe::Tor);
		let shelf = matches!(kind, Recipe::Shelf | Recipe::Reef);
		let drift = Vec2::new(lean, -0.21) * if kind == Recipe::Fin { 0.63 } else { 0.24 };
		let point = |rim: Vec2, h: f32| {
			let p = rim + drift * h.max(0.);
			let cut = if shelf { 0.07 } else { 0.34 } * lean * p.x;
			Vec3::new(p.x, h + h.max(0.) * cut, p.y) * self.half
		};
		let mut vertices = [Vec3::ZERO; 25];
		for side in 0..8 {
			let split = hash_u32_to_unit(seed ^ (side as u32 * 137));
			let bevel = if worn { 0.41 } else { 0.62 } + (split - 0.5) * 0.38;
			let quadrant = [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y][side / 2];
			let rim = quadrant.rotate(Vec2::new(1., if side % 2 == 0 { -bevel } else { bevel }))
				* (0.82 + 0.18 * split);
			let (shoulder, table, rise) = if worn {
				(0.02, 0.48 + 0.12 * split, 0.62 + 0.14 * split)
			} else if kind == Recipe::Fin {
				(0.12, 0.34 + 0.21 * split, 0.61 + 0.28 * split)
			} else if shelf {
				(0.57, 0.84, 0.86 + 0.07 * split)
			} else {
				(0.40, 0.62 + lean * 0.34, 0.69 + 0.22 * split)
			};
			vertices[side] = point(rim * if worn { 0.82 } else { 0.98 }, -1.);
			vertices[8 + side] = point(rim, shoulder + 0.30 * (split - 0.5));
			vertices[16 + side] = point(rim * table, rise);
		}
		vertices[24] = point(Vec2::ZERO, 0.97);
		vertices
	}

	pub(super) fn solid(self) -> SharedShape {
		// Tiny gravel does not warrant a hull. Keep the same fallback for a
		// degenerate input so child indices always follow the patch records.
		if self.half.max_element() >= 0.5 {
			if let Some(hull) = SharedShape::convex_hull(&self.profile()) {
				return hull;
			}
		}
		SharedShape::cuboid(self.half.x * 0.67, self.half.y * 0.9, self.half.z * 0.67)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{Patch, Surface};

	#[test]
	fn packed_seed_and_table_match_reference_shader_vertices() {
		// Normalized vertex 34*3 of the triangle list, table ring, side one.
		// Fixtures from an independent reconstruction of stone.wesl on flat land.
		for (world, kind, seed, vertex) in [
			(1, Recipe::Stone, 5910466, [0.473949, 0.675889, 0.082418]),
			(6, Recipe::Shelf, 2083860, [0.837399, 0.916398, 0.470563]),
			(11, Recipe::Fin, 4575813, [0.174991, 0.662837, 0.086860]),
			(43, Recipe::Crag, 11634214, [0.319199, 0.748676, 0.207943]),
			(51, Recipe::Tor, 12827473, [0.353578, 0.605784, 0.079748]),
		] {
			let patch = Patch::generate(world, (0, 0), |_| Ok(Surface { bed: 0., water: None }))
				.expect("flat");
			let b = patch.blocks.iter().find(|b| b.id.recipe == kind).expect("profile");
			assert_eq!(b.profile_seed(), seed);
			let points = b.profile();
			assert!(
				(points[17] / b.half).abs_diff_eq(Vec3::from_array(vertex), 0.00001),
				"{kind:?}"
			);
			assert!(b.solid().as_convex_polyhedron().is_some());
			for p in points {
				assert!(p.abs().cmple(b.half * 1.5).all());
			}
		}
	}
}
