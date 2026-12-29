//! Authored woody and compact grass presentation for every forest grove recipe.

use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(test)]
use std::sync::MutexGuard;
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use lod::scene::{LodSceneCull, LodSceneCulls, LodSceneLevel, LodSceneStatus};
use vegetation_bush_field::BushPatch;
use vegetation_grass_field::{GrassGpuReadiness, GrassPatch};
use vegetation_tree_field::{TreeFieldSettings, TreeGpuReadiness, TreeGrove};

use super::authored::AuthoredGroveCatalog;

use crate::{ForestGroveTile, ForestLayer};

static GPU_FOREST_VISUALS: AtomicBool = AtomicBool::new(false);
static GPU_FOREST_BACKEND: Mutex<Option<TreeGpuReadiness>> = Mutex::new(None);
static GPU_GRASS_BACKEND: Mutex<Option<GrassGpuReadiness>> = Mutex::new(None);
#[cfg(test)]
static ADMIT_LOCK: Mutex<()> = Mutex::new(());

/// Persistent GPU visuals that replace grove kit meshes after backend admission.
#[derive(Clone, Default)]
pub struct GroveGpuVisuals {
	/// The authoritative source remains alive for physics while the host is resident.
	pub authored: Option<Arc<AuthoredGroveCatalog>>,
	pub trees: Option<TreeGrove>,
	pub bushes: Option<BushPatch>,
	pub grass: Option<GrassPatch>,
	/// Additional recipe contributions retain their biome-specific grass palettes.
	pub additional_grass: Vec<GrassPatch>,
	pub(crate) streamed: bool,
}

impl GroveGpuVisuals {
	pub fn admit(admitted: bool) {
		if let Ok(mut backend) = GPU_FOREST_BACKEND.lock() {
			*backend = None;
		}
		if let Ok(mut backend) = GPU_GRASS_BACKEND.lock() {
			*backend = None;
		}
		GPU_FOREST_VISUALS.store(admitted, Ordering::Relaxed);
	}

	pub(super) fn require_backend(readiness: TreeGpuReadiness) {
		if let Ok(mut backend) = GPU_FOREST_BACKEND.lock() {
			*backend = Some(readiness);
		}
	}

	pub(super) fn require_grass_backend(readiness: GrassGpuReadiness) {
		if let Ok(mut backend) = GPU_GRASS_BACKEND.lock() {
			*backend = Some(readiness);
		}
	}

	pub fn admitted() -> bool {
		GPU_FOREST_VISUALS.load(Ordering::Relaxed)
			&& GPU_FOREST_BACKEND.lock().is_ok_and(|backend| {
				backend.as_ref().is_none_or(TreeGpuReadiness::supports_submission)
			}) && GPU_GRASS_BACKEND.lock().is_ok_and(|backend| {
			backend.as_ref().is_none_or(GrassGpuReadiness::supports_submission)
		})
	}

	/// HCSG generation can precede RenderStartup. Cache the compact source
	/// unless a CPU path is confirmed, independent of transient adapter
	/// readiness. Admission still gates the host that consumes it.
	pub(crate) fn population_requested() -> bool {
		GPU_FOREST_VISUALS.load(Ordering::Relaxed)
			&& GPU_GRASS_BACKEND.lock().is_ok_and(|backend| {
				backend.as_ref().is_some_and(GrassGpuReadiness::wants_population)
			})
	}

	/// The ordinary grass renderer can also present CPU-authored sites.
	/// Use the procedural source on compute adapters. The render queue holds
	/// new populations while the pipeline compiles.
	pub(crate) fn population_admitted() -> bool {
		Self::admitted()
			&& GPU_GRASS_BACKEND.lock().is_ok_and(|backend| {
				backend.as_ref().is_some_and(GrassGpuReadiness::supports_population)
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

	pub fn allows(_tile: &ForestGroveTile) -> bool {
		true
	}

	pub fn grass_patches(&self) -> impl Iterator<Item = &GrassPatch> {
		self.grass.iter().chain(&self.additional_grass)
	}

	/// Grass-only sites, excluding woody plants in mixed recipes.
	pub fn grass_sites(tile: &ForestGroveTile) -> Vec<vegetation_groves::GrovePlantSite> {
		match tile {
			ForestGroveTile::TropicalTufts(grove) => grove.plant_sites(),
			ForestGroveTile::BushScrub(grove) => grove.grass_plant_sites(),
			ForestGroveTile::TropicalUndergrowth(grove) => grove.grass_plant_sites(),
			_ if tile.is_tuft() => tile.plant_sites(),
			_ => Vec::new(),
		}
	}

	pub fn claim(
		tile: &ForestGroveTile,
		_layer: ForestLayer,
		settings: &TreeFieldSettings,
	) -> Self {
		Self::claim_tiles(std::slice::from_ref(tile), settings)
	}

	pub fn claim_tiles(tiles: &[ForestGroveTile], settings: &TreeFieldSettings) -> Self {
		if !Self::admitted() || tiles.is_empty() {
			return Self::default();
		}
		Self::claim_shared(tiles, settings, AuthoredGroveCatalog::grow(tiles))
	}

	pub(crate) fn claim_shared(
		tiles: &[ForestGroveTile],
		settings: &TreeFieldSettings,
		plants: Arc<[vegetation_groves::AuthoredGrovePlant]>,
	) -> Self {
		let grass = tiles
			.iter()
			.filter_map(|tile| {
				let sites = Self::grass_sites(tile);
				(!sites.is_empty()).then(|| super::ground_cover::patch(tile, sites))
			})
			.collect();
		Self::claim_fields(plants, settings, grass)
	}

	pub(crate) fn claim_fields(
		plants: Arc<[vegetation_groves::AuthoredGrovePlant]>,
		settings: &TreeFieldSettings,
		grass: Vec<GrassPatch>,
	) -> Self {
		let slots = grass.iter().map(GrassPatch::slot_count).sum::<usize>();
		if slots > vegetation_grass_field::GrassFieldSettings::default().max_blades as usize {
			warn!("grass site capacity exceeded; retaining complete legacy presentation");
			return Self::default();
		}
		let streamed = GPU_FOREST_BACKEND.lock().is_ok_and(|backend| backend.is_some());
		let catalog = match AuthoredGroveCatalog::from_shared(plants, settings, streamed) {
			Ok(catalog) => catalog,
			Err(reason) => {
				warn!(target: "maybraid.tree_field", reason, "grove admission failed; retaining complete legacy presentation");
				return Self::default();
			}
		};
		let has_wood = !catalog.plants.is_empty();
		// Empty recipes still own an empty catalog, preventing accidental legacy
		// activation when another contribution streams into the logical grove.
		let trees = (has_wood || grass.is_empty()).then(|| TreeGrove(Arc::clone(&catalog.field)));
		let authored = has_wood.then(|| Arc::new(catalog));
		let mut patches = grass.into_iter();
		Self {
			trees,
			authored,
			grass: patches.next(),
			additional_grass: patches.collect(),
			streamed,
			..Self::default()
		}
	}

	/// Primary render field. Mixed groves also emit their compact grass patches;
	/// woody shrubs share the species-preserving authored tree renderer.
	pub fn field_kind(tile: &ForestGroveTile, _layer: ForestLayer) -> GpuFieldKind {
		if tile.is_tuft() && !matches!(tile, ForestGroveTile::TropicalTufts(_)) {
			GpuFieldKind::Grass
		} else {
			// Woody shrubs use the authored tree renderer, not generic bush recipes.
			GpuFieldKind::Tree
		}
	}
}

/// Semantic field classification. Production authored woody shrubs use `Tree`;
/// `Bush` remains available for the procedural bush-field experiment.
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
