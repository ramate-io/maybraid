//! Presentation-neutral snapshot of the existing generated High plant IR.
//!
//! This does not grow another tree or expand a render mesh. Collection boundaries
//! remain intact so physics can apply the same collision policy as the kit path.

use lod::scene::LodSceneLevel;
use material_ref::MaterialRef;
use vegetation_components::{
	FoliageNode, PlacedVegetation, Placement, StickNode, VegetationComponents,
};

/// Species identity is independent of ECS entities and GPU arena addresses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u32)]
pub enum AuthoredSpecies {
	WaialeaPalm = 1,
	DatePalm = 2,
	HonuBanyan = 3,
	SopesBanyan = 4,
	JungleStorybook = 5,
	BraidOak = 6,
	Storybook = 7,
	RorysHeadTrained = 8,
}

impl AuthoredSpecies {
	pub fn label(self) -> &'static str {
		match self {
			Self::WaialeaPalm => "Waialea Palm",
			Self::DatePalm => "Date Palm",
			Self::HonuBanyan => "Honu Banyan",
			Self::SopesBanyan => "Sope's Banyan",
			Self::JungleStorybook => "Jungle Storybook",
			Self::BraidOak => "Braid Oak",
			Self::Storybook => "Storybook",
			Self::RorysHeadTrained => "Rory's Head-Trained",
		}
	}
}

/// One original plant, with world-posed structural and foliage collections.
#[derive(Clone, Debug)]
pub struct AuthoredGrovePlant {
	pub species: AuthoredSpecies,
	pub varietal: &'static str,
	pub variant: u32,
	pub placement: Placement,
	pub sticks: Vec<StickNode>,
	pub foliage: Vec<FoliageNode>,
}

impl AuthoredGrovePlant {
	pub(crate) fn from_vegetation<T: VegetationComponents + Send + Sync + 'static>(
		species: AuthoredSpecies,
		varietal: &'static str,
		variant: u32,
		vegetation: T,
		placement: Placement,
		stick_material: &MaterialRef,
		ball_material: &MaterialRef,
		frond_material: &MaterialRef,
	) -> Self {
		let posed = PlacedVegetation::new(
			vegetation,
			placement,
			stick_material.clone(),
			ball_material.clone(),
			frond_material.clone(),
		);
		Self {
			species,
			varietal,
			variant,
			placement,
			sticks: posed.stick_nodes_for_level(LodSceneLevel::High).flatten(),
			foliage: posed.foliage_nodes_for_level(LodSceneLevel::High).flatten(),
		}
	}

	/// Stable identity from authored pose/species/variant, never a transient index.
	pub fn stable_id(&self) -> u32 {
		let mut id = (self.species as u32).wrapping_mul(0x9e37_79b9) ^ self.variant;
		for byte in self.varietal.bytes() {
			id = (id ^ u32::from(byte)).wrapping_mul(0x85eb_ca6b);
		}
		for value in self.placement.translation.to_array() {
			id = (id ^ value.to_bits()).wrapping_mul(0x85eb_ca6b);
			id ^= id >> 13;
		}
		id
	}
}
