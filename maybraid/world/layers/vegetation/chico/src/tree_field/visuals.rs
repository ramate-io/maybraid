//! Allowlisted, authored GPU grove presentation. Other recipes keep their kits.

use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(test)]
use std::sync::MutexGuard;
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use lod::scene::{LodSceneCull, LodSceneCulls, LodSceneLevel, LodSceneStatus};
use vegetation_bush_field::BushPatch;
use vegetation_grass_field::GrassPatch;
use vegetation_tree_field::{TreeFieldSettings, TreeGpuReadiness, TreeGrove};

use super::authored::AuthoredGroveCatalog;

use crate::{ForestGroveTile, ForestLayer};

static GPU_FOREST_VISUALS: AtomicBool = AtomicBool::new(false);
static GPU_FOREST_BACKEND: Mutex<Option<TreeGpuReadiness>> = Mutex::new(None);
#[cfg(test)]
static ADMIT_LOCK: Mutex<()> = Mutex::new(());

/// Persistent GPU visuals that replace grove kit meshes when the experiment is on.
#[derive(Clone, Default)]
pub struct GroveGpuVisuals {
	/// The authoritative source remains alive for physics while the host is resident.
	pub authored: Option<Arc<AuthoredGroveCatalog>>,
	pub trees: Option<TreeGrove>,
	pub bushes: Option<BushPatch>,
	pub grass: Option<GrassPatch>,
}

impl GroveGpuVisuals {
	pub fn admit(admitted: bool) {
		if let Ok(mut backend) = GPU_FOREST_BACKEND.lock() {
			*backend = None;
		}
		GPU_FOREST_VISUALS.store(admitted, Ordering::Relaxed);
	}

	pub(super) fn require_backend(readiness: TreeGpuReadiness) {
		if let Ok(mut backend) = GPU_FOREST_BACKEND.lock() {
			*backend = Some(readiness);
		}
	}

	pub fn admitted() -> bool {
		GPU_FOREST_VISUALS.load(Ordering::Relaxed)
			&& GPU_FOREST_BACKEND.lock().is_ok_and(|backend| {
				backend.as_ref().is_none_or(TreeGpuReadiness::supports_submission)
			})
	}

	/// Hold this while flipping admission so parallel tests do not race.
	#[cfg(test)]
	pub fn lock_admission() -> MutexGuard<'static, ()> {
		ADMIT_LOCK.lock().unwrap_or_else(|poison| poison.into_inner())
	}

	pub fn replaces_kits(&self) -> bool {
		self.trees.is_some() || self.bushes.is_some() || self.grass.is_some()
	}

	/// GPU shaders own vegetation LOD. CPU presentation is a single High band.
	pub fn cpu_scene_lod_level(&self) -> Option<LodSceneLevel> {
		self.replaces_kits().then_some(LodSceneLevel::High)
	}

	/// No Mid/Low/far CPU band swaps while GPU fields stay nested at High.
	pub fn cpu_scene_lod_status(&self) -> Option<LodSceneStatus> {
		self.replaces_kits().then_some(LodSceneStatus::Unchanged)
	}

	/// Cull leftover non-High roots. Host stream-out is the 1 km present ring.
	pub fn cpu_scene_lod_culls(&self) -> Option<LodSceneCulls> {
		self.replaces_kits().then_some(Self::cpu_high_only_culls())
	}

	pub fn cpu_high_only_culls() -> LodSceneCulls {
		LodSceneCulls::AllOf(vec![
			LodSceneCull::Level(LodSceneLevel::Medium),
			LodSceneCull::Level(LodSceneLevel::Low),
			LodSceneCull::Level(LodSceneLevel::UltraLow),
		])
		.with_customs()
	}

	pub fn allows(tile: &ForestGroveTile) -> bool {
		matches!(
			tile,
			ForestGroveTile::PalmShade(_)
				| ForestGroveTile::JungleMassives(_)
				| ForestGroveTile::TemperateLowerMassives(_)
		)
	}

	pub fn claim(
		tile: &ForestGroveTile,
		_layer: ForestLayer,
		settings: &TreeFieldSettings,
	) -> Self {
		Self::claim_tiles(std::slice::from_ref(tile), settings)
	}

	pub fn claim_tiles(tiles: &[ForestGroveTile], settings: &TreeFieldSettings) -> Self {
		if !Self::admitted() || tiles.is_empty() || tiles.iter().any(|tile| !Self::allows(tile)) {
			return Self::default();
		}
		match AuthoredGroveCatalog::from_tiles(tiles, settings) {
			Ok(catalog) => Self {
				trees: Some(TreeGrove(Arc::clone(&catalog.field))),
				authored: Some(Arc::new(catalog)),
				..Self::default()
			},
			Err(reason) => {
				warn!(target: "maybraid.tree_field", reason, "authored grove admission failed; retaining complete legacy presentation");
				Self::default()
			}
		}
	}

	/// Tuft tiles are always grass. Other plants follow the stacked forest layer:
	/// understory and leftover tuft-layer woody become bushes; canopy becomes trees.
	pub fn field_kind(tile: &ForestGroveTile, layer: ForestLayer) -> GpuFieldKind {
		if Self::allows(tile) {
			return GpuFieldKind::Tree;
		}
		if tile.is_tuft() {
			return GpuFieldKind::Grass;
		}
		match layer {
			ForestLayer::Tufts | ForestLayer::Understory => GpuFieldKind::Bush,
			ForestLayer::LowerCanopy | ForestLayer::UpperCanopy => GpuFieldKind::Tree,
		}
	}
}

/// Which GPU field a forest layer uses. Large canopies become storybook trees;
/// understory becomes bushes; tufts become grass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuFieldKind {
	Tree,
	Bush,
	Grass,
}

impl ForestLayer {
	pub fn gpu_field_kind(self) -> GpuFieldKind {
		match self {
			Self::Tufts => GpuFieldKind::Grass,
			Self::Understory => GpuFieldKind::Bush,
			Self::LowerCanopy | Self::UpperCanopy => GpuFieldKind::Tree,
		}
	}
}
