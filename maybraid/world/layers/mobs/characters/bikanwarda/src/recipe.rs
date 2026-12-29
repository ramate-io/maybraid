//! Inner [`CharacterComponents`] recipe for Bikanwarda.

use bevy::prelude::Component;
use bevy::shape::Aabb3d;
use characters::{
	components::{CharacterComponents, LocomotionCapsule},
	layer::Layers,
	nodes::{PartNode, RigNode},
	species::epiphant::recipe::Epiphant,
	CharacterRecipe,
};
use lod::scene::LodSceneLevel;

use crate::presentation::BikanwardaPresentation;
use crate::spec::{BikanwardaForm, BikanwardaSpec};

/// Semantic Bikanwarda data on the assembly root.
#[derive(Component, Clone, PartialEq)]
pub struct BikanwardaActor {
	pub epiphant: Epiphant,
	pub form: BikanwardaForm,
	pub presentation: BikanwardaPresentation,
	pub uniform_scale: f32,
}

impl Default for BikanwardaActor {
	fn default() -> Self {
		BikanwardaActorRecipe::default().components()
	}
}

/// Config → components for all Bikanwarda forms.
#[derive(Debug, Clone, PartialEq)]
pub struct BikanwardaActorRecipe {
	pub spec: BikanwardaSpec,
}

impl Default for BikanwardaActorRecipe {
	fn default() -> Self {
		Self::for_form(BikanwardaForm::Encounter)
	}
}

impl BikanwardaActorRecipe {
	pub fn for_form(form: BikanwardaForm) -> Self {
		let spec = match form {
			BikanwardaForm::Encounter => BikanwardaSpec::encounter(),
			BikanwardaForm::Ward => BikanwardaSpec::ward(),
			BikanwardaForm::Enraged => BikanwardaSpec::enraged(),
		};
		Self { spec }
	}

	pub fn from_spec(spec: BikanwardaSpec) -> Self {
		Self { spec }
	}

	pub fn uniform_scale(&self) -> f32 {
		self.spec.uniform_scale()
	}

	pub fn locomotion_capsule(&self) -> LocomotionCapsule {
		self.components().locomotion_capsule()
	}
}

impl CharacterRecipe for BikanwardaActorRecipe {
	type Components = BikanwardaActor;

	fn components(&self) -> Self::Components {
		let mut epiphant = Epiphant::from_config(&self.spec.epiphant);
		epiphant.colors = self.spec.presentation.colors.clone();
		BikanwardaActor {
			epiphant,
			form: self.spec.form,
			presentation: self.spec.presentation.clone(),
			uniform_scale: self.uniform_scale(),
		}
	}

	fn clothing_layers(&self) -> Vec<characters::ClothingLayer> {
		Vec::new()
	}
}

impl BikanwardaActor {
	/// Motor hull after encounter uniform scale (matches root [`Transform::scale`]).
	pub fn scaled_locomotion_capsule(&self) -> LocomotionCapsule {
		self.epiphant.locomotion_capsule().scaled(self.uniform_scale)
	}
}

impl CharacterComponents for BikanwardaActor {
	fn locomotion_capsule(&self) -> LocomotionCapsule {
		self.epiphant.locomotion_capsule()
	}

	fn rig_nodes_for_level(&self, level: LodSceneLevel) -> Layers<RigNode> {
		self.epiphant.rig_nodes_for_level(level)
	}

	fn part_nodes_for_level(&self, level: LodSceneLevel) -> Layers<PartNode> {
		// Same skinned / socketed Epiphant parts as every other Epiphant. Each
		// painted slot only swaps its material here; [`crate::textures`] swaps the
		// part's runtime mesh for the re-bound painted mesh (same skin, new UVs).
		self.epiphant.part_nodes_for_level(level).map(|part| {
			match crate::textures::EpiphantTextureSlot::from_part(part.slot) {
				Some(slot) => part.with_material(slot.material_ref(&self.presentation)),
				None => part,
			}
		})
	}

	fn preview_aabb(&self) -> Aabb3d {
		self.scaled_locomotion_capsule().preview_aabb()
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use character_animations::animations::MOUTH_EMIT_SOCKET;
	use characters::assembly::CharacterPartSlot;
	use lod::scene::LodSceneLevel;

	#[test]
	fn bikanwarda_reuses_epiphant_nose_socket_for_bray() {
		let actor = BikanwardaActorRecipe::default().components();
		let parts = actor.part_nodes_for_level(LodSceneLevel::High).flatten();
		let nose = parts
			.iter()
			.find(|part| part.slot == CharacterPartSlot::Nose)
			.expect("epiphant nose part");
		assert_eq!(nose.socket.as_ref().and_then(|s| s.bone), Some(MOUTH_EMIT_SOCKET));
	}

	#[test]
	fn painted_parts_keep_epiphant_skin_socket_and_scene() {
		let actor = BikanwardaActorRecipe::default().components();
		let painted = actor.part_nodes_for_level(LodSceneLevel::High).flatten();
		let epiphant = actor.epiphant.part_nodes_for_level(LodSceneLevel::High).flatten();
		assert_eq!(painted.len(), epiphant.len());
		for (painted, original) in painted.iter().zip(&epiphant) {
			assert_eq!(painted.slot, original.slot);
			assert_eq!(painted.scene, original.scene, "{:?} scene", painted.slot);
			assert_eq!(painted.skin, original.skin, "{:?} skin", painted.slot);
			assert_eq!(painted.socket, original.socket, "{:?} socket", painted.slot);
			assert_eq!(painted.normalization, original.normalization);
			assert_eq!(painted.feature, original.feature);
		}
		for slot in [CharacterPartSlot::BodyMesh, CharacterPartSlot::HeadMesh] {
			let part = painted.iter().find(|part| part.slot == slot).expect("skinned part");
			assert!(part.skin.is_some(), "{slot:?} must stay skinned to the rig");
		}
	}
}
