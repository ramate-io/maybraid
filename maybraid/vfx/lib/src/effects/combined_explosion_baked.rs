//! Houdini's smoke-only Combined Explosion as a single animated density layer.
use bevy::prelude::*;

use crate::{EffectLayer, EffectRecipe, VolumeFlipbookPart};

#[derive(Component, Clone, Debug, EffectRecipe)]
#[effect(name = "combined-explosion-baked", layers = Self::layers)]
pub struct CombinedExplosionBaked;

impl CombinedExplosionBaked {
	fn layers(&self) -> [EffectLayer; 1] {
		[EffectLayer::volume_flipbook(
			VolumeFlipbookPart::new(
				"vfx/dust/combined_explosion_baked/combined_explosion.volume_flipbook.json",
			)
			.with_tint(Color::linear_rgb(0.15, 0.115, 0.092))
			.with_opacity(1.0)
			.with_density_multiplier(1.0),
		)
		.with_name("baked explosion density")]
	}
}
