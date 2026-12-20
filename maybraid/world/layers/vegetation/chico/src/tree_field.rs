//! Every grove recipe shares authored woody structure and compact grass sites
//! with one High-resident GPU owner per logical grove.

pub mod authored;
mod compact;
#[cfg(test)]
mod far_bands;
mod ground_cover;
mod junction;
pub(crate) mod ownership;
#[cfg(test)]
mod parity;
pub(crate) mod residency;
mod visuals;

use bevy::prelude::*;
use vegetation_bush_field::BushFieldPlugin;
use vegetation_grass_field::GrassFieldPlugin;
use vegetation_groves::temperate_lower_massives::{
	configure_storybook_field_area, scout_storybook_field_tile, StorybookFieldArea,
};
use vegetation_tree_field::{requested_world_tree_mode, TreeFieldPlugin, TreeFieldSettings};

use crate::{ForestGroveTile, ForestLayer};

pub use visuals::{GpuFieldKind, GroveGpuVisuals};

const OWNER_DESCRIPTOR_CAPACITY: u32 = 262_144;

pub fn owner_settings() -> TreeFieldSettings {
	TreeFieldSettings {
		max_plants: 8192,
		max_branches: OWNER_DESCRIPTOR_CAPACITY,
		max_leaves: OWNER_DESCRIPTOR_CAPACITY,
		max_per_lod: OWNER_DESCRIPTOR_CAPACITY,
		lod: vegetation_shaders::wesl::LodThresholds::grove_tree(),
		diagnostics: false,
		..default()
	}
}

impl GroveGpuVisuals {
	/// Admission is atomic: rejected content keeps its existing CPU visual path.
	pub fn for_tile(tile: &ForestGroveTile, layer: ForestLayer) -> Self {
		let visuals = Self::claim(tile, layer, &owner_settings());
		if visuals.replaces_kits() {
			info!(
				target: "maybraid.tree_field",
				?layer,
				kind = ?Self::field_kind(tile, layer),
				sites = tile.plant_sites().len(),
				trees = visuals.trees.as_ref().map(|grove| grove.0.plants.len()).unwrap_or(0),
				bushes = visuals.bushes.as_ref().map(|patch| patch.samples.len()).unwrap_or(0),
				grass = visuals.grass.as_ref().map(|patch| patch.samples.len()).unwrap_or(0),
				"grove GPU visuals admitted"
			);
		}
		visuals
	}
}

#[derive(Resource)]
struct GpuForestTrial {
	tile: Option<Vec2>,
	area: StorybookFieldArea,
}

// Native production uses GPU fields when supported. Explicit capture modes also
// work headlessly, while legacy/scout/tile trials retain their comparison arm.
fn requests_gpu_ownership(mode: Option<&str>, native: bool, legacy_trial: bool) -> bool {
	match mode {
		Some("gpu" | "cpu") => true,
		Some(_) => false,
		None => native && !legacy_trial,
	}
}

pub(super) fn register_world_tree_field(app: &mut App) {
	if std::env::var_os("MAYBRAID_TREE_DIAGNOSTICS").is_some() {
		app.add_systems(PostUpdate, ownership::audit);
	}
	let mode = requested_world_tree_mode();
	let configured_mode = std::env::var("MAYBRAID_EXPERIMENT_TREE_FIELD").ok();
	let native = app.get_sub_app(bevy::render::RenderApp).is_some();
	if mode.is_none() && std::env::var("MAYBRAID_EXPERIMENT_TREE_FIELD_SCOUT").as_deref() == Ok("1")
	{
		scout_storybook_field_tile();
		return;
	}
	let tile = std::env::var("MAYBRAID_EXPERIMENT_TREE_FIELD_TILE")
		.ok()
		.as_deref()
		.and_then(parse_tile);
	let area = StorybookFieldArea::from_env().unwrap_or(StorybookFieldArea::Neighborhood);
	if !requests_gpu_ownership(configured_mode.as_deref(), native, tile.is_some()) {
		if let Some(tile) = tile {
			configure_storybook_field_area(tile, area, false);
		}
		return;
	}
	// Catalogs, presenters, and High Admit live on the main world. GPU encode
	// plugins no-op without RenderApp; kit replacement must not wait for a
	// main-world RenderAdapter at Startup (that resource lives in RenderApp).
	GroveGpuVisuals::admit(true);
	if let Some(tile) = tile {
		// The grove wrapper owns complete replacement. Keep the older per-tree
		// Storybook experiment in inventory-only mode so a capacity rejection
		// (or a typed /show grove) still renders every legacy plant.
		let _ = configure_storybook_field_area(tile, area, false);
	}
	app.add_plugins(TreeFieldPlugin)
		.add_plugins(BushFieldPlugin)
		.add_plugins(GrassFieldPlugin)
		.insert_resource(GpuForestTrial { tile, area })
		.add_systems(Startup, apply_owner_forest_settings);
	if native {
		residency::install(app);
		GroveGpuVisuals::require_backend(
			app.world().resource::<vegetation_tree_field::TreeGpuReadiness>().clone(),
		);
		GroveGpuVisuals::require_grass_backend(
			app.world().resource::<vegetation_grass_field::GrassGpuReadiness>().clone(),
		);
	}
}

fn parse_tile(raw: &str) -> Option<Vec2> {
	let (x, z) = raw.split_once(',')?;
	let tile = Vec2::new(x.trim().parse().ok()?, z.trim().parse().ok()?);
	tile.is_finite().then_some(tile)
}

fn apply_owner_forest_settings(
	trial: Res<GpuForestTrial>,
	mut settings: ResMut<TreeFieldSettings>,
) {
	let diagnostics = settings.diagnostics;
	*settings = owner_settings();
	settings.diagnostics = diagnostics;
	info!(
		target: "maybraid.tree_field",
		tile = ?trial.tile, area = ?trial.area, capacity = settings.max_plants,
		"GPU visual ownership admitted for all 41 grove recipes"
	);
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::grove::forest_world_sample;
	use crate::{ForestGroveKind, ForestGroveRecipe, ForestLayer};
	use vegetation_groves::GroveExtent;

	#[test]
	fn pending_render_startup_does_not_change_the_cached_grass_source() {
		let _lock = GroveGpuVisuals::lock_admission();
		GroveGpuVisuals::admit(true);
		assert!(!GroveGpuVisuals::population_requested());
		GroveGpuVisuals::require_grass_backend(Default::default());
		GroveGpuVisuals::require_backend(Default::default());
		assert!(GroveGpuVisuals::population_requested());
		assert!(!GroveGpuVisuals::population_admitted());
		GroveGpuVisuals::admit(false);
		assert!(!GroveGpuVisuals::population_requested());
	}

	#[test]
	fn world_backend_pending_keeps_legacy_without_changing_direct_admission() {
		let _lock = GroveGpuVisuals::lock_admission();
		GroveGpuVisuals::admit(true);
		GroveGpuVisuals::require_backend(vegetation_tree_field::TreeGpuReadiness::default());
		assert!(!GroveGpuVisuals::admitted());
		GroveGpuVisuals::admit(true);
		assert!(GroveGpuVisuals::admitted());
		GroveGpuVisuals::admit(false);
	}

	#[test]
	fn native_defaults_require_renderer_and_preserve_explicit_legacy_trials() {
		assert!(requests_gpu_ownership(None, true, false));
		assert!(!requests_gpu_ownership(None, false, false));
		assert!(!requests_gpu_ownership(None, true, true));
		assert!(!requests_gpu_ownership(Some("legacy"), true, false));
		assert!(!requests_gpu_ownership(Some("off"), true, false));
		assert!(requests_gpu_ownership(Some("gpu"), false, true));
		assert!(requests_gpu_ownership(Some("cpu"), false, true));
	}

	#[test]
	fn exact_finite_tile_coordinate_is_required() {
		assert_eq!(parse_tile("1746.8, 1037.9"), Some(Vec2::new(1746.8, 1037.9)));
		assert!(parse_tile("1,2,3").is_none());
		assert!(parse_tile("1,inf").is_none());
	}

	#[test]
	fn omitted_env_keeps_headless_legacy_kits() {
		let _lock = GroveGpuVisuals::lock_admission();
		let previous_mode = std::env::var("MAYBRAID_EXPERIMENT_TREE_FIELD").ok();
		let previous_shadows = std::env::var("MAYBRAID_SHADOWS").ok();
		unsafe {
			std::env::remove_var("MAYBRAID_EXPERIMENT_TREE_FIELD");
			std::env::remove_var("MAYBRAID_SHADOWS");
		}
		GroveGpuVisuals::admit(false);
		let mut app = App::new();
		register_world_tree_field(&mut app);
		assert!(!GroveGpuVisuals::admitted());
		assert!(app.world().get_resource::<vegetation_tree_field::TreeGroveCatalog>().is_none());
		assert!(app.world().get_resource::<vegetation_bush_field::BushGroveCatalog>().is_none());
		assert!(app
			.world()
			.get_resource::<vegetation_grass_field::GrassGroveCatalog>()
			.is_none());
		unsafe {
			match previous_mode {
				Some(value) => std::env::set_var("MAYBRAID_EXPERIMENT_TREE_FIELD", value),
				None => std::env::remove_var("MAYBRAID_EXPERIMENT_TREE_FIELD"),
			}
			match previous_shadows {
				Some(value) => std::env::set_var("MAYBRAID_SHADOWS", value),
				None => std::env::remove_var("MAYBRAID_SHADOWS"),
			}
		}
	}

	#[test]
	fn gpu_env_adds_tree_bush_and_grass_plugins_without_duplicate_retain_policy() {
		use bevy::render::extract_resource::ExtractResourcePlugin;
		use vegetation_grass_field::GroveRetainPolicy;

		struct RestoreEnv {
			mode: Option<String>,
			shadows: Option<String>,
		}
		impl Drop for RestoreEnv {
			fn drop(&mut self) {
				unsafe {
					match &self.mode {
						Some(value) => std::env::set_var("MAYBRAID_EXPERIMENT_TREE_FIELD", value),
						None => std::env::remove_var("MAYBRAID_EXPERIMENT_TREE_FIELD"),
					}
					match &self.shadows {
						Some(value) => std::env::set_var("MAYBRAID_SHADOWS", value),
						None => std::env::remove_var("MAYBRAID_SHADOWS"),
					}
				}
			}
		}

		let _lock = GroveGpuVisuals::lock_admission();
		let _restore = RestoreEnv {
			mode: std::env::var("MAYBRAID_EXPERIMENT_TREE_FIELD").ok(),
			shadows: std::env::var("MAYBRAID_SHADOWS").ok(),
		};
		unsafe {
			std::env::set_var("MAYBRAID_EXPERIMENT_TREE_FIELD", "gpu");
			std::env::set_var("MAYBRAID_SHADOWS", "off");
		}
		GroveGpuVisuals::admit(false);
		let mut app = App::new();
		app.add_plugins(MinimalPlugins);
		app.add_plugins(AssetPlugin::default());
		register_world_tree_field(&mut app);
		assert!(GroveGpuVisuals::admitted());
		assert!(app.is_plugin_added::<TreeFieldPlugin>());
		assert!(app.is_plugin_added::<BushFieldPlugin>());
		assert!(app.is_plugin_added::<GrassFieldPlugin>());
		assert!(app.is_plugin_added::<ExtractResourcePlugin<GroveRetainPolicy>>());
		assert!(app.world().get_resource::<GroveRetainPolicy>().is_some());
		assert!(app.world().get_resource::<vegetation_tree_field::TreeGroveCatalog>().is_some());
		assert!(app.world().get_resource::<vegetation_bush_field::BushGroveCatalog>().is_some());
		assert!(app
			.world()
			.get_resource::<vegetation_grass_field::GrassGroveCatalog>()
			.is_some());
	}

	#[test]
	fn area_1746_present_ring_selects_tree_bush_and_grass() {
		use crate::{ForestExtent, ForestLayer, ForestSelection, GROVE_PRESENT_RADIUS_M};

		let selection = ForestSelection::default();
		let at = Vec3::new(1746.8, 0.0, 1037.9);
		let region = ForestExtent::xz_radius_aabb(at, GROVE_PRESENT_RADIUS_M);
		let mut trees = 0usize;
		let mut bushes = 0usize;
		let mut grass = 0usize;
		for forest in ForestExtent::cells_overlapping(region) {
			let layers = selection.layers_for(forest);
			for layer in ForestLayer::ALL {
				if layer.kind(layers).is_none() {
					continue;
				}
				match layer {
					ForestLayer::Tufts => grass += 1,
					ForestLayer::Understory => bushes += 1,
					ForestLayer::LowerCanopy | ForestLayer::UpperCanopy => trees += 1,
				}
			}
		}
		assert!(trees > 0, "Area 1746 present ring must include canopy");
		assert!(bushes > 0, "Area 1746 present ring must include understory");
		assert!(grass > 0, "Area 1746 present ring must include tufts");
	}

	fn grow(kind: ForestGroveKind) -> ForestGroveTile {
		let extent = GroveExtent::new(Vec3::ZERO, Vec3::new(100.0, 1.0, 100.0));
		ForestGroveRecipe::uniform(kind, extent).grow(&forest_world_sample())
	}

	fn lod_at(translation: Vec3) -> (Transform, bevy::shape::Aabb3d) {
		(
			Transform::from_translation(translation),
			bevy::shape::Aabb3d::from_min_max(Vec3::ZERO, Vec3::ONE),
		)
	}

	fn with_lod<R>(translation: Vec3, f: impl FnOnce(&lod::lod_ref::LodRef<'_>) -> R) -> R {
		use lod::lod_ref::LodRef;
		let (xf, bounds) = lod_at(translation);
		let lod_ref = LodRef {
			entity: Entity::PLACEHOLDER,
			previous_transform: &xf,
			current_transform: &xf,
			bounds: &bounds,
		};
		f(&lod_ref)
	}

	fn assert_empty_kit_chunks(host: &crate::ChicoGroveHost) {
		use lod::scene::LodScene;
		use lod::scene::LodSceneLevel;
		with_lod(Vec3::new(0.0, 20.0, 40.0), |lod_ref| {
			for level in [
				LodSceneLevel::High,
				LodSceneLevel::Medium,
				LodSceneLevel::Low,
				LodSceneLevel::UltraLow,
			] {
				let chunks = host.scene_chunks_with_level(lod_ref, level);
				assert_eq!(
					chunks.total_primitives(),
					1,
					"GPU host must not emit kit chunks at {level:?}"
				);
			}
			assert_eq!(host.scene_lod_level(lod_ref), LodSceneLevel::High);
			assert_eq!(host.scene_lod_level_from_levels(&[]), LodSceneLevel::High);
		});
		with_lod(Vec3::new(0.0, 20.0, crate::GROVE_PRESENT_RADIUS_M + 500.0), |lod_ref| {
			assert_eq!(host.scene_lod_level(lod_ref), LodSceneLevel::High);
			assert!(!host
				.scene_lod_culls(lod_ref, LodSceneLevel::High)
				.should_cull(LodSceneLevel::High));
			assert!(host
				.scene_lod_culls(lod_ref, LodSceneLevel::High)
				.should_cull(LodSceneLevel::UltraLow));
		});
	}

	#[test]
	fn all_41_groves_admit_complete_authored_wood_and_grass_sites() {
		let _lock = GroveGpuVisuals::lock_admission();
		GroveGpuVisuals::admit(true);
		let mut admitted = 0;
		for kind in ForestGroveKind::ALL {
			let tile = grow(*kind);
			let expected_grass = GroveGpuVisuals::grass_sites(&tile).len();
			let expected_plants = tile.plant_sites().len();
			assert!(GroveGpuVisuals::allows(&tile), "{kind:?}");
			let host = crate::ChicoGroveHost::new(tile, kind.gpu_layer());
			let visuals = host.gpu_visuals();
			assert!(visuals.replaces_kits(), "{kind:?} did not admit complete source");
			assert_empty_kit_chunks(&host);
			assert!(visuals.bushes.is_none(), "woodyshrubs must retain authored species");
			assert_eq!(
				visuals.grass_patches().map(|patch| patch.samples.len()).sum::<usize>(),
				expected_grass,
				"{kind:?}"
			);
			assert_eq!(
				visuals.authored.as_ref().map_or(0, |source| source.plants.len()) + expected_grass,
				expected_plants,
				"{kind:?} lost or duplicated an authored plant"
			);
			if let Some(source) = &visuals.authored {
				assert_eq!(
					visuals.trees.as_ref().map(|grove| grove.0.plants.len()),
					Some(source.plants.len())
				);
			}
			admitted += 1;
		}
		assert_eq!(admitted, 41);
		GroveGpuVisuals::admit(false);
	}

	#[test]
	fn grove_admission_never_truncates_to_fit_capacity() {
		let _lock = GroveGpuVisuals::lock_admission();
		GroveGpuVisuals::admit(true);
		let tile = grow(ForestGroveKind::PalmShade);
		let settings = TreeFieldSettings { max_plants: 0, ..owner_settings() };
		assert!(!GroveGpuVisuals::claim(&tile, ForestLayer::UpperCanopy, &settings).replaces_kits());
		GroveGpuVisuals::admit(false);
		assert!(!GroveGpuVisuals::claim(&tile, ForestLayer::UpperCanopy, &owner_settings())
			.replaces_kits());
	}

	#[test]
	fn mixed_grove_has_one_owner_for_all_authored_and_grass_contributions() {
		let _lock = GroveGpuVisuals::lock_admission();
		GroveGpuVisuals::admit(true);
		let tiles = [
			grow(ForestGroveKind::PalmShade),
			grow(ForestGroveKind::Orchard),
			grow(ForestGroveKind::LowBush),
			grow(ForestGroveKind::TropicalTufts),
			grow(ForestGroveKind::TallGrass),
		];
		let expected_grass =
			tiles.iter().map(|tile| GroveGpuVisuals::grass_sites(tile).len()).sum::<usize>();
		let hosts = crate::ChicoGroveHost::for_tiles(&tiles, ForestLayer::LowerCanopy);
		assert_eq!(hosts.len(), 1);
		let visuals = hosts[0].gpu_visuals();
		assert!(visuals.trees.is_some());
		assert!(visuals.grass.is_some());
		assert_eq!(
			visuals.grass_patches().map(|patch| patch.samples.len()).sum::<usize>(),
			expected_grass
		);
		assert_empty_kit_chunks(&hosts[0]);
		GroveGpuVisuals::admit(false);
		let legacy = crate::ChicoGroveHost::for_tiles(&tiles, ForestLayer::LowerCanopy);
		assert_eq!(legacy.len(), tiles.len());
		assert!(legacy.iter().all(|host| !host.gpu_visuals().replaces_kits()));
	}
}
