//! Presentation-neutral snapshot of the existing generated High plant IR.
//!
//! Both gameplay and GPU visuals consume one immutable tree-local skeleton.

#[path = "crown_tree.rs"]
mod crown_tree;
#[path = "authored_roots.rs"]
mod roots;
#[path = "wood_skeleton.rs"]
mod skeleton;

pub use skeleton::{WoodSkeleton, MIN_STICK_COLLIDER_LENGTH_M, MIN_STICK_COLLIDER_RADIUS_M};

use bevy_math::Vec3;
use sbs_trees::grove_wood::GroveWood;
use std::sync::Arc;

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

/// One original plant with a shared structural graph and posed foliage.
#[derive(Clone, Debug)]
pub struct AuthoredGrovePlant {
	pub species: AuthoredSpecies,
	pub varietal: &'static str,
	pub variant: u32,
	pub placement: Placement,
	/// Posed kits for legacy presentation only. Empty on the shared path.
	pub sticks: Vec<StickNode>,
	/// True generated graph, with IDs distinct from vector indices.
	pub wood: Option<WoodSkeleton>,
	/// Complete unsampled fronds; when Some, GPU foliage bypasses High frond IR.
	pub fronds: Option<Vec<AnalyticFrond>>,
	pub stick_material: MaterialRef,
	pub frond_material: MaterialRef,
	pub foliage: Vec<FoliageNode>,
}

impl AuthoredGrovePlant {
	pub(crate) fn from_vegetation<T: GroveWood + Send + Sync + 'static>(
		species: AuthoredSpecies,
		varietal: &'static str,
		variant: u32,
		vegetation: Arc<T>,
		placement: Placement,
		stick_material: &MaterialRef,
		ball_material: &MaterialRef,
		frond_material: &MaterialRef,
		gpu: bool,
	) -> Self {
		// Build directly from the same placement, variation and materials.
		// No per-instance chain export, High sampling or kit realization.
		if gpu {
			if let Some(tree) = crown_tree::CrownTree::build(species, varietal, variant, placement)
			{
				let (wood, foliage) = tree.finish(species, variant, placement, ball_material);
				return Self {
					species,
					varietal,
					variant,
					placement,
					sticks: Vec::new(),
					wood: Some(wood),
					fronds: None,
					stick_material: stick_material.clone(),
					frond_material: frond_material.clone(),
					foliage: vec![foliage],
				};
			}
		}
		let branches = vegetation.authored_wood();
		let (wood, root_edges) = if gpu {
			let wood = branches.map(|edges| {
				WoodSkeleton::grow(species, variant, edges, vegetation.wood_profile(), placement)
			});
			(wood, Vec::new())
		} else {
			let apron = branches
				.map(|edges| {
					let world: Vec<_> =
						edges.into_iter().map(|edge| edge.transformed(placement)).collect();
					roots::apron(species, variant, &world, placement)
				})
				.unwrap_or_default();
			(None, apron)
		};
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
		let mut sticks = if gpu {
			Vec::new()
		} else {
			posed.stick_nodes_for_level(LodSceneLevel::High).flatten()
		};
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

	/// World-space playable spans, including the individual halves of crooked hops.
	pub fn collision_edges(&self) -> impl Iterator<Item = WoodBranch> + '_ {
		self.wood.iter().flat_map(WoodSkeleton::collision_edges)
	}

	/// Conservative world-space bounds for collision admission, cached at growth.
	pub fn collision_bounds(&self) -> Option<(Vec3, Vec3)> {
		self.wood.as_ref().and_then(WoodSkeleton::collision_bounds)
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
			assert!(plant.sticks.is_empty());
			assert!(plant.collision_bounds().is_some());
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
			assert!(!old.sticks.is_empty());
			assert!(old.wood.is_none());
			assert!(new.collision_edges().count() >= 9);
			assert_eq!(old.stable_id(), new.stable_id());
		}
		Ok(())
	}
}
