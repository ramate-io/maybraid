//! Authored woody and compact grass presentation for every forest grove recipe.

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
static GPU_GRASS_BACKEND: Mutex<Option<vegetation_grass_field::GrassGpuReadiness>> =
	Mutex::new(None);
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

	pub(super) fn require_grass_backend(readiness: vegetation_grass_field::GrassGpuReadiness) {
		if let Ok(mut backend) = GPU_GRASS_BACKEND.lock() {
			*backend = Some(readiness);
		}
	}

	pub fn admitted() -> bool {
		GPU_FOREST_VISUALS.load(Ordering::Relaxed)
			&& GPU_FOREST_BACKEND.lock().is_ok_and(|backend| {
				backend.as_ref().is_none_or(TreeGpuReadiness::supports_submission)
			}) && GPU_GRASS_BACKEND.lock().is_ok_and(|backend| {
			backend
				.as_ref()
				.is_none_or(vegetation_grass_field::GrassGpuReadiness::supports_submission)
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
		let mut catalog = match AuthoredGroveCatalog::from_tiles(tiles, settings) {
			Ok(catalog) => catalog,
			Err(reason) => {
				warn!(target: "maybraid.tree_field", reason, "grove admission failed; retaining complete legacy presentation");
				return Self::default();
			}
		};
		// Reserve real address ranges before suppressing legacy kits. Native GPU
		// catalogs use these same offsets, so fragmentation cannot evade the cap.
		if let Ok(backend) = GPU_FOREST_BACKEND.lock() {
			if let Some(backend) = backend.as_ref() {
				let counts = [
					catalog.field.plants.len(),
					catalog.field.branches.len(),
					catalog.field.leaves.len(),
				];
				let Some(lease) = backend.reserve(counts) else {
					warn!(
						"tree residency capacity exceeded; retaining complete legacy presentation"
					);
					return Self::default();
				};
				Arc::make_mut(&mut catalog.field).gpu_reservation = Some(lease);
			}
		}
		let mut grass = Vec::new();
		let mut sites_total = 0usize;
		for tile in tiles {
			let sites = Self::grass_sites(tile);
			if sites.is_empty() {
				continue;
			}
			sites_total += sites.len();
			if sites_total
				> vegetation_grass_field::GrassFieldSettings::default().max_blades as usize
			{
				warn!("grass site capacity exceeded; retaining complete legacy presentation");
				return Self::default();
			}
			let seed = vegetation_tree_field::TreePatch::seed_from_origin(sites[0].root);
			use vegetation_grass_field::GrassSpecies;
			let species = match tile {
				ForestGroveTile::TropicalUndergrowth(_) => GrassSpecies::fern(),
				ForestGroveTile::TropicalTufts(_) | ForestGroveTile::MonsterGrass(_) => {
					GrassSpecies::tropical()
				}
				ForestGroveTile::BushScrub(_) | ForestGroveTile::WildGrass(_) => {
					GrassSpecies::dry()
				}
				ForestGroveTile::TallGrass(_) => GrassSpecies::marsh(),
				_ => GrassSpecies::meadow(),
			};
			let patch = GrassPatch::from_oriented_height_sites(
				seed,
				sites.into_iter().map(|site| site.oriented_height()),
			)
			.with_species(species)
			.with_grove_residency();
			grass.push(match tile {
				ForestGroveTile::CommonTufts(_) => patch.with_ground_cover(2.15),
				ForestGroveTile::WildGrass(_) => patch.with_ground_cover(1.6),
				_ => patch.with_gpu_tufts(),
			});
		}
		if let Ok(backend) = GPU_GRASS_BACKEND.lock() {
			if let Some(backend) = backend.as_ref() {
				for patch in &mut grass {
					let Some(lease) = backend.reserve(patch.samples.len()) else {
						warn!("grass residency capacity exceeded; retaining complete legacy presentation");
						return Self::default();
					};
					patch.gpu_reservation = Some(lease);
				}
			}
		}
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
