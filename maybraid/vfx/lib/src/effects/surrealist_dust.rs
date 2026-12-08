//! One baked rolling cloud, composed in Rust with independently configured grains.
use crate::{EffectLayer, EffectLayerGroup, EffectRecipe, ParticleBurst, VolumeFlipbookPart};
use bevy::prelude::*;

/// The body keeps its baked internal motion. Grains are simulated by shared Hanabi
/// bursts; changing their direction, speed, seed, or timing does not rebake the body.
#[derive(Component, Clone, Debug, EffectRecipe)]
#[effect(name = "surrealist-dust", layers = Self::layers)]
pub struct SurrealistDust {
	pub radius: f32,
	pub body: VolumeFlipbookPart,
	/// Particle count and distributions for each burst.
	pub grains: ParticleBurst,
	pub grain_bursts: u32,
	pub grain_delay: f32,
	pub grain_interval: f32,
}

impl Default for SurrealistDust {
	fn default() -> Self {
		let color = Color::linear_rgb(0.65, 0.44, 0.25);
		Self {
			radius: 1.0,
			body: VolumeFlipbookPart::new(Self::DENSITY).with_tint(color),
			grains: ParticleBurst {
				count: 7,
				spawn_radius: 0.6,
				direction: Vec3::Z,
				spread: 0.7,
				speed: Vec2::new(0.15, 0.7),
				upward_speed: Vec2::new(0.1, 0.5),
				lifetime: Vec2::new(0.45, 1.1),
				size: Vec2::new(0.008, 0.018),
				gravity: Vec3::new(0.0, -0.5, 0.0),
				color,
			},
			grain_bursts: 4,
			grain_delay: 0.2,
			grain_interval: 0.3,
		}
	}
}

impl SurrealistDust {
	pub const DENSITY: &'static str = "vfx/surrealist_dust/surrealist.volume_flipbook.json";

	pub fn layers(&self) -> EffectLayerGroup {
		let body = EffectLayer::volume_flipbook(self.body.clone())
			.with_name("baked rolling cloud")
			.into_group();
		let grains = self
			.grains
			.clone()
			.layers()
			.repeated(self.grain_bursts)
			.staggered(self.grain_interval)
			.delayed(self.grain_delay);
		EffectLayerGroup::from_groups([body, grains]).scaled(self.radius)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::EffectPart;

	#[test]
	fn body_configuration_and_grain_choreography_are_independent() -> Result<(), String> {
		let recipe = SurrealistDust {
			radius: 2.0,
			body: VolumeFlipbookPart::new(SurrealistDust::DENSITY)
				.with_opacity(0.6)
				.with_density_multiplier(1.4),
			grains: ParticleBurst { count: 5, direction: Vec3::X, ..default() },
			grain_bursts: 3,
			grain_delay: 0.4,
			grain_interval: 0.2,
		};
		let definition = recipe.effect_definition();
		assert_eq!(definition.layers.len(), 4);
		let EffectPart::VolumeFlipbook(body) = &definition.layers[0].part else {
			return Err("missing cloud".into());
		};
		assert_eq!(body.flipbook.path, SurrealistDust::DENSITY);
		assert_eq!(body.opacity, 0.6);
		assert_eq!(body.density_multiplier, 1.4);
		for (index, layer) in definition.layers[1..].iter().enumerate() {
			let EffectPart::ParticleBurst(grains) = &layer.part else {
				return Err("expected shared particle burst".into());
			};
			assert_eq!(grains.count, 5);
			assert_eq!(grains.direction, Vec3::X);
			assert!((layer.delay - (0.4 + index as f32 * 0.2)).abs() < 1e-6);
			assert_eq!(layer.scale, 2.0);
		}
		assert_eq!(definition.layers[0].scale, 2.0);
		Ok(())
	}

	#[test]
	fn disabling_grains_leaves_only_the_body() {
		let no_bursts = SurrealistDust { grain_bursts: 0, ..default() };
		let no_particles =
			SurrealistDust { grains: ParticleBurst { count: 0, ..default() }, ..default() };
		assert_eq!(no_bursts.effect_definition().layers.len(), 1);
		assert_eq!(no_particles.effect_definition().layers.len(), 1);
	}
}
