//! Cartoon landing assembled in Rust from reusable geometry, motion, and surface.
use bevy::prelude::*;

use crate::{EffectLayerGroup, EffectRecipe, LandingLobes};

#[derive(Component, Clone, Debug, Default, EffectRecipe)]
#[effect(name = "cartoon-dust", layers = Self::layers)]
pub struct CartoonDust {
	pub landing: LandingLobes,
}

impl CartoonDust {
	pub fn layers(&self) -> EffectLayerGroup {
		self.landing.layers()
	}
}

#[cfg(test)]
mod tests {
	use crate::{CartoonDust, EffectPart, EffectRecipe};

	#[test]
	fn recipe_uses_only_procedural_mesh_layers() {
		let recipe = CartoonDust::default();
		let definition = recipe.effect_definition();
		assert_eq!(definition.name, "cartoon-dust");
		assert_eq!(definition.layers.len(), 3);
		assert!(definition.layers.iter().all(|layer| matches!(&layer.part, EffectPart::Mesh(_))));
	}
}
