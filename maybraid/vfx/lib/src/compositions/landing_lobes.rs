//! Seeded landing arrangement and analytic motion; geometry is the only baked input.

pub(crate) mod motion;
mod tuning;

use bevy::prelude::*;

use crate::compositions::landing_lobes::motion::{Puff, State};
use crate::{EffectLayer, EffectLayerGroup, LobeKind, MeshPart, MeshRef, ToonDissolve};

/// Parameters for the two central, surrounding, and trailing landing lobes.
/// Values are sampled per instance; modifying this description affects future spawns.
#[derive(Clone, Debug)]
pub struct LandingMotion {
	/// Total lobes, bounded to 64. Zero produces no bodies.
	pub count: u32,
	/// Uniform size of geometry and the radial arrangement.
	pub radius: f32,
	/// Multiplier for travel from each initial radius (1 preserves reference motion).
	pub strength: f32,
	/// Additional local displacement by the end of travel, before radius scaling.
	pub direction: Vec3,
	/// Total authored seconds. Instance playback scales the shared clock separately.
	pub duration: f64,
	/// Offset to each lobe's normalized dissolve start; endpoints remain fully gone.
	pub dissolve_offset: f32,
}

impl Default for LandingMotion {
	fn default() -> Self {
		Self {
			count: 16,
			radius: 1.0,
			strength: 1.0,
			direction: Vec3::ZERO,
			duration: Puff::DURATION,
			dissolve_offset: 0.0,
		}
	}
}

impl LandingMotion {
	pub(crate) fn resolved(&self) -> Self {
		Self {
			count: self.count.min(64),
			radius: if self.radius.is_finite() { self.radius.clamp(0.001, 100.0) } else { 1.0 },
			strength: if self.strength.is_finite() { self.strength.clamp(0.0, 10.0) } else { 1.0 },
			direction: if self.direction.is_finite() {
				self.direction.clamp_length_max(100.0)
			} else {
				Vec3::ZERO
			},
			duration: if self.duration.is_finite() {
				self.duration.clamp(0.01, 60.0)
			} else {
				Puff::DURATION
			},
			dissolve_offset: if self.dissolve_offset.is_finite() {
				self.dissolve_offset.clamp(-0.9, 0.9)
			} else {
				0.0
			},
		}
	}

	pub(crate) fn sample(&self, seed: u64) -> Vec<Puff> {
		// Preserve the original u32 seed fixtures while allowing all 64 instance bits
		// to affect the arrangement. No runtime random stream is consumed per frame.
		let seed = seed as u32 ^ (seed >> 32) as u32;
		let mut puffs = Puff::table(seed, self.count);
		for puff in &mut puffs {
			puff.configure(self.strength, self.dissolve_offset);
		}
		puffs
	}

	pub(crate) fn state(&self, puff: &Puff, age: f64) -> Option<State> {
		let mut state = puff.state(age * Puff::DURATION / self.duration)?;
		let t = (state.age / puff.lifetime / Puff::TRAVEL_END).clamp(0.0, 1.0) as f32;
		let travel = 1.0 - (1.0 - t).powi(3);
		state.transform.translation =
			(state.transform.translation + self.direction * self.strength * travel) * self.radius;
		state.transform.scale *= self.radius;
		Some(state)
	}

	pub(crate) fn lifetime(&self, puff: &Puff) -> f32 {
		((puff.birth + puff.lifetime) * self.duration / Puff::DURATION) as f32
	}
}

/// Composition of three interchangeable mesh assets and a procedural landing.
/// `.layers()` needs no world, handles, export scripts, or sampled animation assets.
#[derive(Clone, Debug)]
pub struct LandingLobes {
	pub meshes: [MeshRef; 3],
	pub motion: LandingMotion,
	pub surface: ToonDissolve,
}

impl Default for LandingLobes {
	fn default() -> Self {
		Self {
			meshes: ["Shoulder", "Column", "Swept"]
				.map(|name| MeshRef::path(format!("vfx/dust/bodies/{name}.glb#Mesh0/Primitive0"))),
			motion: LandingMotion::default(),
			surface: ToonDissolve::default(),
		}
	}
}

impl LandingLobes {
	pub fn layers(&self) -> EffectLayerGroup {
		let motion = self.motion.resolved();
		if motion.count == 0 {
			return EffectLayerGroup::default();
		}
		EffectLayerGroup::new(self.meshes.iter().enumerate().map(|(variant, mesh)| {
			EffectLayer::mesh(
				MeshPart::duration_from_lobes(
					format!("landing mesh {variant}"),
					mesh.clone(),
					LobeKind::Smoke,
					Vec::new(),
				)
				.with_landing_motion(motion.clone(), variant, self.meshes.clone())
				.with_toon_surface(self.surface.clone()),
			)
		}))
	}
}

#[cfg(test)]
mod tests;
