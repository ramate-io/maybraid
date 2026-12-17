//! Indexed XZ lattice with longest-edge bisection. Adjacent chunks at the
//! same pitch can construct their common boundary independently.

use crate::terrain::sampling::{RefinementHint, SamplingDomain};
use bevy::prelude::*;
use chunk::cascade::CascadeChunk;
use std::collections::HashMap;

// Integer coordinates allow at most five halvings per axis.
const DIVISIONS: u32 = 32;
// Ignore sub-decimetre noise and relax the vertical tolerance with LOD.
const MIN_VERTICAL_ERROR_M: f32 = 0.1;
const VERTICAL_ERROR_PER_PITCH: f32 = 1. / 16.;

#[derive(Default)]
pub(crate) struct Grid {
	#[cfg(test)]
	pub(crate) elevation_samples: usize,
	/// Local XZ positions and corresponding world-space heights.
	pub(crate) points: Vec<Vec2>,
	pub(crate) heights: Vec<f32>,
	pub(crate) triangles: Vec<[u32; 3]>,
}

struct Sample {
	height: f32,
	index: Option<u32>,
}

struct Builder<'a, F> {
	origin: Vec2,
	step: f32,
	hints: &'a [RefinementHint],
	height: F,
	samples: HashMap<UVec2, Sample>,
	grid: Grid,
}

impl Grid {
	pub(crate) fn build(
		chunk: &CascadeChunk,
		hints: &[RefinementHint],
		height: impl Fn(Vec2) -> f32,
	) -> Option<Self> {
		let extent = chunk.extent_vec().xz();
		if extent.x != extent.y || chunk.omit.is_some() {
			return None;
		}
		let n = chunk.resolution() as u32;
		let mut builder = Builder {
			origin: chunk.origin.xz(),
			step: extent.x / (n * DIVISIONS) as f32,
			hints,
			height,
			samples: HashMap::with_capacity((2 * n as usize + 1).pow(2)),
			grid: Grid::default(),
		};
		for j in 0..n {
			for i in 0..n {
				builder.square(UVec2::new(i, j) * DIVISIONS);
			}
		}
		debug!(
			"adaptive grid at {:?}: {} hints, {} elevations, {} vertices, {} triangles",
			chunk.origin,
			hints.len(),
			builder.samples.len(),
			builder.grid.points.len(),
			builder.grid.triangles.len()
		);
		#[cfg(test)]
		{
			builder.grid.elevation_samples = builder.samples.len();
		}
		Some(builder.grid)
	}
}

impl<F: Fn(Vec2) -> f32> Builder<'_, F> {
	fn sample(&mut self, key: UVec2) -> &mut Sample {
		self.samples.entry(key).or_insert_with(|| Sample {
			height: (self.height)(self.origin + key.as_vec2() * self.step),
			index: None,
		})
	}

	fn vertex(&mut self, key: UVec2) -> u32 {
		let index = self.grid.points.len() as u32;
		let sample = self.sample(key);
		if let Some(i) = sample.index {
			return i;
		}
		sample.index = Some(index);
		let height = sample.height;
		self.grid.points.push(key.as_vec2() * self.step);
		self.grid.heights.push(height);
		index
	}

	fn emit(&mut self, keys: [UVec2; 3]) {
		let tri = keys.map(|v| self.vertex(v));
		self.grid.triangles.push(tri);
	}

	// A child hypotenuse of length L has its midpoint L/2 from its
	// parent's. Since distance to a region is 1-Lipschitz and
	// HALO * (sqrt(2) - 1) >= 1/2, a hinted split implies both parents
	// split. Thus both sides reach the same decision on a shared edge.
	fn hinted(&self, a: UVec2, c: UVec2) -> bool {
		let delta = a.as_vec2() - c.as_vec2();
		if delta.length_squared() <= 2. {
			return false;
		}
		let p = self.origin + ((a + c) / 2).as_vec2() * self.step;
		let length = delta.length() * self.step;
		self.hints.iter().any(|hint| {
			length > hint.target_pitch * std::f32::consts::SQRT_2
				&& hint.distance(p) <= SamplingDomain::SPLIT_HALO * length
		})
	}

	fn triangle(&mut self, a: UVec2, b: UVec2, c: UVec2, split: bool) {
		if split || self.hinted(a, c) {
			let mid = (a + c) / 2;
			self.triangle(b, mid, a, false);
			self.triangle(c, mid, b, false);
		} else {
			self.emit([a, b, c]);
		}
	}

	// Limit geometric probes to one extra halving, at most (2n+1)^2
	// samples including all base vertices. Only hints can go deeper.
	fn midpoint_error(&mut self, a: UVec2, b: UVec2) -> bool {
		let linear = (self.sample(a).height + self.sample(b).height) * 0.5;
		let error = (self.sample((a + b) / 2).height - linear).abs();
		let pitch = self.step * DIVISIONS as f32;
		error > (pitch * VERTICAL_ERROR_PER_PITCH).max(MIN_VERTICAL_ERROR_M)
	}

	fn square(&mut self, a: UVec2) {
		let c = a + UVec2::splat(DIVISIONS);
		let b = UVec2::new(a.x, c.y);
		let d = UVec2::new(c.x, a.y);
		let sides = [(a, b), (b, c), (c, d), (d, a)];
		let splits = sides.map(|(u, v)| self.midpoint_error(u, v));

		// Error can be large on just one side, even with zero diagonal
		// error. Force the whole diagonal to split for any marked side,
		// but never propagate that decision to the other three sides.
		if splits.contains(&true) || self.hinted(a, c) || self.midpoint_error(a, c) {
			let center = (a + c) / 2;
			for ((u, v), split) in sides.into_iter().zip(splits) {
				self.triangle(v, center, u, split);
			}
		} else {
			self.emit([a, b, c]);
			self.emit([c, d, a]);
		}
	}
}

#[cfg(test)]
mod tests;
