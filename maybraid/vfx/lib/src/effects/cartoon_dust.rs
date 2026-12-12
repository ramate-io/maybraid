//! A cartoon cloud preset composed from static geometry and shared layer curves.
use bevy::prelude::*;

use crate::{
	DissolveNoise, EffectLayer, EffectLayerGroup, EffectRecipe, LayerMotion, LayerVariation,
	MeshPart, NoiseOctave, ScalarCurve, ToonDissolve,
};

/// Central, ring, and trailing bodies. All geometry joins the initial readiness gate;
/// scale curves keep later bodies invisible until their authored birth phase.
#[derive(Component, Clone, Debug, EffectRecipe)]
#[effect(name = "cartoon-dust", layers = Self::layers)]
pub struct CartoonDust {
	/// Total bodies, capped at 64; zero disables the recipe.
	pub count: u32,
	/// Uniform multiplier on geometry, placement, and travel.
	pub radius: f32,
	/// Travel multiplier, clamped to 0..10. Does not change growth or brightness.
	pub strength: f32,
	/// Additional displacement in recipe-local coordinates, before strength/radius.
	pub direction: Vec3,
	/// Authored reference seconds; instance playback scales the runtime clock.
	pub duration: f32,
}

impl Default for CartoonDust {
	fn default() -> Self {
		Self { count: 16, radius: 1.0, strength: 1.0, direction: Vec3::ZERO, duration: 1.05 }
	}
}

/// Leaf art values approximating the delivered landing, described in CARTOON_DUST.md.
/// Birth/expiry are fractions of the recipe duration; radii and size are unscaled.
struct Band {
	birth: Vec2,
	expiry: f32,
	radii: Vec2,
	size: Vec3,
	dissolve_start: f32,
}

impl CartoonDust {
	pub fn layers(&self) -> EffectLayerGroup {
		let recipe = self.resolved();
		let central = recipe.count.min(2);
		let trailing = if recipe.count >= 5 { 2 } else { 0 };
		let ring = recipe.count - central - trailing;
		EffectLayerGroup::from_groups([
			recipe.band(
				"center",
				central,
				Band {
					birth: Vec2::new(0.0, 0.018),
					expiry: 0.30,
					radii: Vec2::new(0.01, 0.09),
					size: Vec3::new(0.095, 0.071, 0.092),
					dissolve_start: 0.33,
				},
			),
			recipe.band(
				"ring",
				ring,
				Band {
					birth: Vec2::new(0.027, 0.135),
					expiry: 1.0,
					radii: Vec2::new(0.14, 0.84),
					size: Vec3::new(0.292, 0.146, 0.275),
					dissolve_start: 0.61,
				},
			),
			recipe.band(
				"trail",
				trailing,
				Band {
					birth: Vec2::new(0.143, 0.179),
					expiry: 0.88,
					radii: Vec2::new(0.37, 0.87),
					size: Vec3::new(0.210, 0.105, 0.198),
					dissolve_start: 0.59,
				},
			),
		])
		.scaled(recipe.radius)
	}

	fn band(&self, name: &str, count: u32, band: Band) -> EffectLayerGroup {
		const MESHES: [&str; 3] = ["Shoulder", "Column", "Swept"];
		EffectLayerGroup::new((0..count).map(|index| {
			let phase = band.birth.x
				+ (band.birth.y - band.birth.x) * index as f32
					/ count.saturating_sub(1).max(1) as f32;
			let phase = phase / band.expiry;
			let at = |fraction| phase + (1.0 - phase) * fraction;
			let angle = std::f32::consts::TAU * index as f32 / count as f32;
			let mesh =
				format!("vfx/dust/bodies/{}.glb#Mesh0/Primitive0", MESHES[index as usize % 3]);
			let part = MeshPart::new(mesh, self.duration * band.expiry)
				.with_surface(Self::surface())
				.with_dissolve_curve(
					ScalarCurve::smooth(0.0, 1.0).during(at(band.dissolve_start), at(0.96)),
				);
			EffectLayer::mesh(part)
				.with_name(format!("cartoon {name} {index}"))
				.with_transform(Transform::from_scale(band.size).with_translation(Vec3::Y * 0.004))
				.with_motion(LayerMotion {
					// radial() rotates local +X outward; undo it for the common drift.
					displacement: (Vec3::X * (band.radii.y - band.radii.x)
						+ Quat::from_rotation_y(angle) * self.direction)
						* self.strength,
					travel: ScalarCurve::ease_out(0.0, 1.0).during(phase, at(0.84)),
					scale: ScalarCurve::smooth(0.0, 1.0).during(phase, at(0.25)),
					yaw: ScalarCurve::smooth(
						std::f32::consts::FRAC_PI_2,
						std::f32::consts::FRAC_PI_2 + 0.075,
					)
					.during(phase, at(0.75)),
					..default()
				})
		}))
		.radial(band.radii.x)
		.varied(LayerVariation {
			translation: Vec3::new(0.012, 0.0, 0.012),
			yaw: 0.12,
			scale: 0.18,
			delay: 0.0,
		})
	}

	pub(crate) fn surface() -> ToonDissolve {
		ToonDissolve {
			light_direction: Vec3::new(-3.8, 5.5, 3.0),
			thresholds: Vec2::new(0.04, 0.62),
			colors: [
				Color::linear_rgb(0.34, 0.19, 0.085),
				Color::linear_rgb(0.58, 0.37, 0.17),
				Color::linear_rgb(0.84, 0.59, 0.31),
			],
			noise: DissolveNoise {
				octaves: [
					NoiseOctave { frequency: 2.2, weight: 0.7, offset: Vec3::ZERO },
					NoiseOctave {
						frequency: 4.4,
						weight: 0.3,
						offset: Vec3::new(19.3, -7.1, 11.7),
					},
				],
				..default()
			},
		}
	}

	fn resolved(&self) -> Self {
		let defaults = Self::default();
		Self {
			count: self.count.min(64),
			radius: if self.radius.is_finite() {
				self.radius.clamp(0.001, 100.0)
			} else {
				defaults.radius
			},
			strength: if self.strength.is_finite() {
				self.strength.clamp(0.0, 10.0)
			} else {
				defaults.strength
			},
			direction: if self.direction.is_finite() {
				self.direction.clamp_length_max(100.0)
			} else {
				Vec3::ZERO
			},
			duration: if self.duration.is_finite() {
				self.duration.clamp(0.01, 60.0)
			} else {
				defaults.duration
			},
		}
	}
}

#[cfg(test)]
mod tests;
