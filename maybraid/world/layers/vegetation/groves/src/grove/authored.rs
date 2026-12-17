//! Presentation-neutral snapshot of the existing generated High plant IR.
//!
//! This does not grow another tree or expand a render mesh. Collection boundaries
//! remain intact so physics can apply the same collision policy as the kit path.

#[path = "authored_roots.rs"]
mod roots;

use lod::scene::LodSceneLevel;
use material_ref::MaterialRef;
use vegetation_components::{
	AnalyticFrond, FoliageNode, PlacedVegetation, Placement, StickNode, VegetationComponents,
	WoodBranch,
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
	FriendsConifer = 9,
	NorthernConifer = 10,
	LiamsConifer = 11,
	TemperateConifer = 12,
	VaseTree = 13,
	PenmarchTorch = 14,
	KamakuraTorch = 15,
	HighBushShoots = 16,
	SimplemansHedge = 17,
	PalmBush = 18,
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
			Self::FriendsConifer => "Friends Conifer",
			Self::NorthernConifer => "Northern Conifer",
			Self::LiamsConifer => "Liams Conifer",
			Self::TemperateConifer => "Temperate Conifer",
			Self::VaseTree => "Vase Tree",
			Self::PenmarchTorch => "Penmarch Torch",
			Self::KamakuraTorch => "Kamakura Torch",
			Self::HighBushShoots => "High Bush Shoots",
			Self::SimplemansHedge => "Simplemans Hedge",
			Self::PalmBush => "Palm Bush",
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
	/// High wood IR plus structural root aprons, using the existing collision policy.
	pub sticks: Vec<StickNode>,
	/// True generated graph, with IDs distinct from vector indices.
	pub wood: Option<Vec<WoodBranch>>,
	/// Complete unsampled fronds; when Some, GPU foliage bypasses High frond IR.
	pub fronds: Option<Vec<AnalyticFrond>>,
	pub stick_material: MaterialRef,
	pub frond_material: MaterialRef,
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
		gpu: bool,
	) -> Self {
		let mut structural = vegetation.authored_wood().map(|branches| {
			branches
				.into_iter()
				.map(|branch| branch.transformed(placement))
				.collect::<Vec<_>>()
		});
		let root_edges = structural
			.as_ref()
			.map(|wood| roots::apron(species, variant, wood, placement))
			.unwrap_or_default();
		if let Some(wood) = &mut structural {
			wood.extend(root_edges.iter().copied());
		}
		let wood = gpu.then_some(structural).flatten();
		let fronds = gpu
			.then(|| vegetation.analytic_fronds())
			.flatten()
			.map(|curves| curves.into_iter().map(|curve| curve.transformed(placement)).collect());
		let posed = PlacedVegetation::new(
			vegetation,
			placement,
			stick_material.clone(),
			ball_material.clone(),
			frond_material.clone(),
		);
		let mut sticks = posed.stick_nodes_for_level(LodSceneLevel::High).flatten();
		sticks.extend(root_edges.iter().filter_map(|edge| {
			StickNode::from_segment(edge.start, edge.end, edge.start_radius)
				.map(|node| node.with_material(stick_material.clone()))
		}));
		Self {
			species,
			varietal,
			variant,
			placement,
			sticks,
			foliage: if fronds.is_some() {
				Vec::new()
			} else {
				posed.foliage_nodes_for_level(LodSceneLevel::High).flatten()
			},
			wood,
			fronds,
			stick_material: stick_material.clone(),
			frond_material: frond_material.clone(),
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

#[cfg(test)]
mod tests {
	use crate::palm_shade::PalmShadeCell;
	use crate::{GroveCellVariant, GroveExtent, PalmShade};
	use bevy_math::Vec3;

	#[test]
	fn gpu_palms_export_unsampled_controls_while_legacy_keeps_rachis_kits() -> anyhow::Result<()> {
		let extent = GroveExtent::new(Vec3::ZERO, Vec3::new(100.0, 1.0, 100.0));
		let placements = [
			GroveCellVariant::new(PalmShadeCell::TowerWaialeaPalm, Vec3::new(10.0, 0.0, 20.0), 1.0),
			GroveCellVariant::new(PalmShadeCell::ShadeDatePalm, Vec3::new(50.0, 0.0, 60.0), 0.9),
		];
		let grove = PalmShade::from_placements(&placements, Default::default(), &extent, 4);
		let gpu = grove.gpu_authored_plants();
		assert_eq!(gpu.len(), 2);
		for plant in &gpu {
			assert!(plant.foliage.is_empty());
			assert!(!plant.sticks.is_empty());
			assert!(!plant
				.wood
				.as_ref()
				.ok_or_else(|| anyhow::anyhow!("missing wood source"))?
				.is_empty());
			let fronds =
				plant.fronds.as_ref().ok_or_else(|| anyhow::anyhow!("missing palm controls"))?;
			assert!(!fronds.is_empty());
			assert!(fronds
				.iter()
				.all(|curve| curve.leaflet_count <= 32 && curve.origin.is_finite()));
		}
		let legacy = grove.authored_plants();
		for (old, new) in legacy.iter().zip(&gpu) {
			assert!(!old.foliage.is_empty());
			assert!(old.fronds.is_none());
			assert_eq!(old.sticks, new.sticks);
			assert_eq!(old.stable_id(), new.stable_id());
		}
		Ok(())
	}
}
