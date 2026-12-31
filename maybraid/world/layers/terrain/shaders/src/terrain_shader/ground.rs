//! World-aligned habitat weights for the shared terrain material.
use bevy::{prelude::*, render::render_resource::ShaderType};

/// Four forest centers beyond the anchor in every direction. With 1600 m
/// forests this covers the 3840 m background stream, its snap margin and
/// interpolation taps even when the viewer is at the edge of a forest.
const WIDTH: usize = 9;
const COUNT: usize = WIDTH * WIDTH;

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct TerrainGroundUniform {
	/// XY are the signed indices of the first sample, Z is inverse cell
	/// spacing, W is the half-width of a transition in grid units.
	pub grid: Vec4,
	/// Row-major arid, meadow, understory and cool woodland weights.
	pub weights: [Vec4; COUNT],
	/// Braid grass, fern, needles and broadleaf litter. Unassigned weight
	/// retains the local climate's ordinary turf.
	pub habitat: [Vec4; COUNT],
	/// Linear RGB multiplier for the forest floor, W is windblown sand.
	pub pigment: [Vec4; COUNT],
}

impl Default for TerrainGroundUniform {
	fn default() -> Self {
		// Standalone terrain previews retain their authored material.
		Self {
			grid: Vec4::ZERO,
			weights: [Vec4::ZERO; COUNT],
			habitat: [Vec4::ZERO; COUNT],
			pigment: [Vec3::ONE.extend(0.0); COUNT],
		}
	}
}

impl TerrainGroundUniform {
	pub fn around(
		center: IVec2,
		spacing: f32,
		influence: f32,
		mut sample: impl FnMut(IVec2) -> Vec4,
	) -> Self {
		Self::around_habitats(center, spacing, influence, |at| (sample(at), Vec4::ZERO))
	}

	pub fn around_habitats(
		center: IVec2,
		spacing: f32,
		influence: f32,
		mut sample: impl FnMut(IVec2) -> (Vec4, Vec4),
	) -> Self {
		Self::around_pigments(center, spacing, influence, |at| {
			let (climate, species) = sample(at);
			(climate, species, Vec3::ONE.extend(0.0))
		})
	}

	pub fn around_pigments(
		center: IVec2,
		spacing: f32,
		influence: f32,
		mut sample: impl FnMut(IVec2) -> (Vec4, Vec4, Vec4),
	) -> Self {
		let mut pigment = [Vec4::ZERO; COUNT];
		let origin = center - IVec2::splat(WIDTH as i32 / 2);
		let mut habitat = [Vec4::ZERO; COUNT];
		let weights = std::array::from_fn(|i| {
			let (climate, species, color) =
				sample(origin + IVec2::new((i % WIDTH) as i32, (i / WIDTH) as i32));
			habitat[i] = species;
			pigment[i] = color;
			climate
		});
		Self {
			grid: Vec4::new(origin.x as f32, origin.y as f32, spacing.recip(), influence / spacing),
			weights,
			habitat,
			pigment,
		}
	}

	/// CPU equivalent of the shader's four-corner interpolation, for
	/// consumers that need the same ground mixture before mesh presentation.
	pub fn interpolate(
		position: Vec2,
		spacing: f32,
		influence: f32,
		sample: impl Fn(IVec2) -> Vec4,
	) -> Vec4 {
		// Match ground_weights in terrain_shader.wesl. The 96 m displacement
		// keeps the four interpolation taps inside the 3x3 grove neighborhood.
		let warp = Vec2::new((position.y * 0.0063).sin(), (position.x * 0.0057).sin());
		let grid = (position + warp * 96.0) * spacing.recip();
		let base = grid.floor().as_ivec2();
		let width = influence / spacing;
		let t = ((grid - grid.floor() - Vec2::splat(0.5 - width)) / (2.0 * width))
			.clamp(Vec2::ZERO, Vec2::ONE);
		let f = t * t * (Vec2::splat(3.0) - 2.0 * t);
		let row = |at| sample(at).lerp(sample(at + IVec2::X), f.x);
		row(base).lerp(row(base + IVec2::Y), f.y)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn habitat_and_climate_share_one_sample_per_cell() {
		let mut calls = 0;
		let anchor = IVec2::new(-3, 7);
		let grid = TerrainGroundUniform::around_habitats(anchor, 1600.0, 500.0, |at| {
			calls += 1;
			if at == anchor {
				(Vec4::Y, Vec4::X)
			} else {
				(Vec4::W, Vec4::Z)
			}
		});
		assert_eq!(calls, COUNT);
		for i in 0..COUNT {
			let expected = if i == COUNT / 2 { (Vec4::Y, Vec4::X) } else { (Vec4::W, Vec4::Z) };
			assert_eq!((grid.weights[i], grid.habitat[i]), expected);
		}
	}

	#[test]
	fn neighboring_windows_share_the_same_signed_world_samples() {
		let sample = |p: IVec2| Vec4::new(p.x as f32, p.y as f32, 0.0, 0.0);
		let a = TerrainGroundUniform::around(IVec2::ZERO, 1600.0, 500.0, sample);
		let b = TerrainGroundUniform::around(-IVec2::X, 1600.0, 500.0, sample);
		for row in 0..WIDTH {
			let start = row * WIDTH;
			assert_eq!(a.weights[start..start + WIDTH - 1], b.weights[start + 1..start + WIDTH]);
		}
		let corner =
			TerrainGroundUniform::interpolate(Vec2::new(-800.0, 800.0), 1600.0, 500.0, sample);
		assert!((-0.65..-0.5).contains(&corner.x));
		assert!((0.50..0.65).contains(&corner.y));
	}
}
