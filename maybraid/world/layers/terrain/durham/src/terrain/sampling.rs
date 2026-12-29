//! Bounded queries for surface extraction. Distances and pitches are world metres.
//! A producer describes where fidelity matters without choosing the mesher.

use crate::terrain::{ComposedTerrain, TerrainSdf};
use bevy::{prelude::*, shape::Aabb3d};
use chunk::cascade::CascadeChunk;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceTopology {
	/// Single upper surface within the requested bounds.
	Heightfield,
	/// A volume operation may introduce multiple crossings.
	Volumetric,
	/// No certificate. Preserve the full volume.
	Unknown,
}

/// A seed for local refinement. Distance is a conservative lower bound
/// with Lipschitz constant at most one, including inside the contour.
#[derive(Debug, Clone, Copy)]
pub struct RefinementHint {
	region: Region,
	pub target_pitch: f32,
}

#[derive(Debug, Clone, Copy)]
enum Region {
	Segment { a: Vec2, delta: Vec2, inv_length_sq: f32, radius: f32, half_band: f32 },
	Ellipse { center: Vec2, axis: Vec2, inv_radii: Vec2, minor: f32, half_band: f32 },
	Rectangle { min: Vec2, max: Vec2 },
}

impl RefinementHint {
	/// A zero radius refines a path. Positive radii refine its offset contour.
	pub fn segment(a: Vec2, b: Vec2, radius: f32, half_band: f32, target_pitch: f32) -> Self {
		let delta = b - a;
		let inv_length_sq = delta.length_squared().max(f32::MIN_POSITIVE).recip();
		Self {
			region: Region::Segment {
				a,
				delta,
				inv_length_sq,
				radius: radius.max(0.),
				half_band: half_band.max(0.),
			},
			target_pitch,
		}
	}

	pub fn point(center: Vec2, radius: f32, target_pitch: f32) -> Self {
		Self::segment(center, center, 0., radius, target_pitch)
	}

	pub fn rectangle(min: Vec2, max: Vec2, target_pitch: f32) -> Self {
		Self { region: Region::Rectangle { min: min.min(max), max: min.max(max) }, target_pitch }
	}

	pub fn ellipse(
		center: Vec2,
		radii: Vec2,
		rotation: f32,
		half_band: f32,
		target_pitch: f32,
	) -> Self {
		let radii = radii.max(Vec2::splat(0.001));
		Self {
			region: Region::Ellipse {
				center,
				axis: Vec2::from_angle(rotation),
				inv_radii: radii.recip(),
				minor: radii.min_element(),
				half_band: half_band.max(0.),
			},
			target_pitch,
		}
	}

	pub fn distance(&self, p: Vec2) -> f32 {
		match self.region {
			Region::Segment { a, delta, inv_length_sq, radius, half_band } => {
				let t = ((p - a).dot(delta) * inv_length_sq).clamp(0., 1.);
				((p.distance(a + delta * t) - radius).abs() - half_band).max(0.)
			}
			Region::Ellipse { center, axis, inv_radii, minor, half_band } => {
				let d = p - center;
				let radial = (Vec2::new(d.dot(axis), d.dot(axis.perp())) * inv_radii).length();
				((radial - 1.).abs() * minor - half_band).max(0.)
			}
			Region::Rectangle { min, max } => p.distance(p.clamp(min, max)),
		}
	}
}

/// Query shared by the producers of a tile. The enclosing radius and
/// split halo keep relevant hints even when their owner is in another tile.
#[derive(Debug, Clone, Copy)]
pub struct SamplingDomain {
	pub bounds: Aabb3d,
	pub pitch: f32,
}

impl SamplingDomain {
	/// The longest bisection edge is the base diagonal. See the proof
	/// of shared-edge agreement in the adaptive grid builder.
	pub(crate) const SPLIT_HALO: f32 = 1.25;

	pub fn for_chunk(chunk: &CascadeChunk) -> Self {
		let extent = chunk.extent_vec();
		Self {
			bounds: Aabb3d::from_min_max(chunk.origin, chunk.origin + extent),
			pitch: extent.x.max(extent.z) / chunk.resolution() as f32,
		}
	}

	pub fn accepts(&self, hint: RefinementHint) -> bool {
		if !(hint.target_pitch > 0. && hint.target_pitch < self.pitch) {
			return false;
		}
		let min = Vec3::from(self.bounds.min).xz();
		let half = (Vec3::from(self.bounds.max).xz() - min) * 0.5;
		let halo = Self::SPLIT_HALO * std::f32::consts::SQRT_2 * self.pitch;
		hint.distance(min + half) <= half.length() + halo
	}
}

pub trait SurfaceModel {
	fn topology(&self, _bounds: Aabb3d) -> SurfaceTopology {
		SurfaceTopology::Unknown
	}
	fn refinement_hints(&self, _domain: SamplingDomain) -> Vec<RefinementHint> {
		Vec::new()
	}
}

impl SurfaceModel for TerrainSdf {
	fn topology(&self, bounds: Aabb3d) -> SurfaceTopology {
		if bounds.min.y < self.bedrock_level() {
			SurfaceTopology::Volumetric
		} else {
			SurfaceTopology::Heightfield
		}
	}

	fn refinement_hints(&self, domain: SamplingDomain) -> Vec<RefinementHint> {
		let mut hints = Vec::new();
		for op in self.modulations() {
			op.refinement_hints(domain, &mut |h| {
				if domain.accepts(h) {
					hints.push(h)
				}
			});
		}
		hints
	}
}

impl SurfaceModel for ComposedTerrain {
	fn topology(&self, bounds: Aabb3d) -> SurfaceTopology {
		let Some(tube) = self.tube() else {
			return self.terrain().topology(bounds);
		};
		// The existing cap function clamps the axial parameter. Do not
		// assume finite end bounds. A cylinder about the infinite axis
		// is conservative for an unperturbed, nondegenerate tube.
		let Some(axis) = (tube.ray_end - tube.ray_start).try_normalize() else {
			return SurfaceTopology::Unknown;
		};
		if tube.noise.is_some() || tube.flanging <= -1. {
			return SurfaceTopology::Unknown;
		}
		let radius = tube.ellipse.radii.abs().max_element() * (1. + tube.flanging.max(0.));
		let half = Vec3::from(bounds.max - bounds.min) * 0.5;
		let center = Vec3::from(bounds.min) + half;
		if (center - tube.ray_start).cross(axis).length() > radius + half.length() {
			self.terrain().topology(bounds)
		} else {
			SurfaceTopology::Volumetric
		}
	}

	fn refinement_hints(&self, domain: SamplingDomain) -> Vec<RefinementHint> {
		self.terrain().refinement_hints(domain)
	}
}

#[cfg(test)]
mod tests;
