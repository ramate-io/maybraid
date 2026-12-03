//! A baked density body composed with procedural, independently timed grains.
use bevy::prelude::*;

use crate::{DustGrains, EffectLayer, EffectLayerGroup, EffectRecipe, VolumeFlipbookPart};

/// Radius scales the baked body and the complete local grain placement once.
/// Strength changes grain launch speeds; it does not resimulate the baked flow.
#[derive(Component, Clone, Debug, EffectRecipe)]
#[effect(name = "surrealist-dust", layers = Self::layers)]
pub struct SurrealistDust {
	pub radius: f32,
	/// Body tint. Grain color is independent; use `VfxSpawn::tint` for the whole effect.
	pub color: Color,
	pub grains: DustGrains,
	/// Artistic local density shading, independent of scene lights. Zero disables it.
	pub shading: f32,
}

impl Default for SurrealistDust {
	fn default() -> Self {
		Self {
			radius: 1.0,
			color: Color::linear_rgb(0.65, 0.44, 0.25),
			grains: DustGrains::default(),
			shading: 0.9,
		}
	}
}

impl SurrealistDust {
	pub const DENSITY: &'static str = "vfx/surrealist_dust/surrealist.volume_flipbook.json";

	pub fn layers(&self) -> EffectLayerGroup {
		let body = EffectLayer::volume_flipbook(
			VolumeFlipbookPart::new(Self::DENSITY)
				.with_tint(self.color)
				.with_illumination(Vec3::new(-3.8, 5.5, 3.0), self.shading),
		)
		.with_name("rolling body and fine dust")
		.into_group();
		EffectLayerGroup::from_groups([body, self.grains.layers()]).scaled(self.radius)
	}
}

#[cfg(test)]
mod tests {
	use crate::{DustGrains, SurrealistDust};
	use crate::{EffectPart, EffectRecipe};
	use bevy::prelude::*;

	#[test]
	fn zero_grains_and_zero_bursts_leave_no_particle_layers() {
		assert_eq!(DustGrains { count: 0, ..default() }.layers().into_iter().count(), 0);
		assert_eq!(DustGrains { bursts: 0, ..default() }.layers().into_iter().count(), 0);
	}

	#[test]
	fn recipe_is_resource_free_and_keeps_body_and_grains_independent() -> Result<(), String> {
		let recipe = SurrealistDust {
			radius: 2.0,
			grains: DustGrains { count: 11, bursts: 3, delay: 0.4, interval: 0.2, ..default() },
			..default()
		};
		let definition = recipe.effect_definition();
		assert_eq!(definition.layers.len(), 4);
		let EffectPart::VolumeFlipbook(body) = &definition.layers[0].part else {
			return Err("missing density body".into());
		};
		assert_eq!(body.flipbook.path, SurrealistDust::DENSITY);
		let mut total = 0;
		for (index, layer) in definition.layers[1..].iter().enumerate() {
			let EffectPart::ParticleBurst(burst) = &layer.part else {
				return Err("expected a runtime burst".into());
			};
			total += burst.count;
			assert!((layer.delay - (0.4 + index as f32 * 0.2)).abs() < 1e-6);
			assert_eq!(layer.scale, 2.0);
		}
		assert_eq!(total, 11);
		Ok(())
	}
}
