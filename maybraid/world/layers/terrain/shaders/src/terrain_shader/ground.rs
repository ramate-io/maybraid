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
}

impl Default for TerrainGroundUniform {
	fn default() -> Self {
		// Standalone terrain previews retain their authored material.
		Self { grid: Vec4::ZERO, weights: [Vec4::ZERO; COUNT] }
	}
}

impl TerrainGroundUniform {
	pub fn around(
		center: IVec2,
		spacing: f32,
		influence: f32,
		mut sample: impl FnMut(IVec2) -> Vec4,
	) -> Self {
		let origin = center - IVec2::splat(WIDTH as i32 / 2);
		Self {
			grid: Vec4::new(origin.x as f32, origin.y as f32, spacing.recip(), influence / spacing),
			weights: std::array::from_fn(|i| {
				sample(origin + IVec2::new((i % WIDTH) as i32, (i / WIDTH) as i32))
			}),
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
		let grid = position * spacing.recip();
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
		assert_eq!(corner, Vec4::new(-0.5, 0.5, 0.0, 0.0));
	}
}
