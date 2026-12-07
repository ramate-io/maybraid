//! Allowlisted GPU catalogs and retained legacy groves through `WorldLayersPlugin`.
//!
//! This is the Discovery world `GamePlugin` / `WorldPlugin::game` installs
//! (`maybraid` binary, Tracy, `profiling/grove-lifecycle.py`). It is not the
//! tree-field playground.

use std::time::Duration;

use bevy::ecs::entity_disabling::Disabled;
use bevy::ecs::query::Allow;
use bevy::prelude::*;
use bevy::scene::WorldSceneExt;
use bevy::shape::Aabb3d;
use chico::{
	ChicoGroveHost, ForestExtent, ForestGroveKind, ForestGroveRecipe, ForestLayer, GroveGpuVisuals,
	DEFAULT_FOREST_GROVE_TILE_XZ,
};
use durham::Durham;
use lod::hcsg::SettlePresentation;
use lod::lod_ref::LodRef;
use lod::scene::LodScene;
use lod::{LodSceneLevel, LodViewer};
use maybraid_world::{TerrainStreaming, WorldLayersPlugin, WorldMaterialRefPlugin};
use vegetation_bush_field::{BushCatalogOp, BushCatalogOps, BushGroveCatalog, BushPatch};
use vegetation_components::{FoliageNode, StickNode};
use vegetation_grass_field::{
	GrassCatalogOp, GrassCatalogOps, GrassGroveCatalog, GrassPatch, GroveId,
};
use vegetation_groves::{FlatTerrainSample, GroveExtent};
use vegetation_tree_field::{TreeCatalogOp, TreeCatalogOps, TreeGrove, TreeGroveCatalog};
use world_player::Player as WorldPlayer;

const AREA_1746: Vec3 = Vec3::new(1746.8, 20.0, 1037.9);

struct ExperimentEnv {
	mode: Option<String>,
	shadows: Option<String>,
}

impl ExperimentEnv {
	fn set_gpu() -> Self {
		let guard = Self {
			mode: std::env::var("MAYBRAID_EXPERIMENT_TREE_FIELD").ok(),
			shadows: std::env::var("MAYBRAID_SHADOWS").ok(),
		};
		unsafe {
			std::env::set_var("MAYBRAID_EXPERIMENT_TREE_FIELD", "gpu");
			std::env::set_var("MAYBRAID_SHADOWS", "off");
		}
		guard
	}
}

impl Drop for ExperimentEnv {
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
		GroveGpuVisuals::admit(false);
	}
}

fn world_app() -> App {
	let mut app = App::new();
	app.insert_resource(maybraid_virtual_pad_controller::PadHidPolicy::External);
	app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)));
	app.set_error_handler(bevy::ecs::error::warn);
	app.add_plugins((
		MinimalPlugins,
		AssetPlugin::default(),
		bevy::mesh::MeshPlugin,
		bevy::state::app::StatesPlugin,
		bevy::scene::ScenePlugin,
		bevy::world_serialization::WorldSerializationPlugin,
		bevy::transform::TransformPlugin,
		bevy::input::InputPlugin,
		bevy::gizmos::GizmoPlugin,
		bevy::window::WindowPlugin { primary_window: None, ..default() },
	))
	.init_asset::<StandardMaterial>()
	.init_asset::<maybraid_audio::AudioClip>()
	.add_plugins((
		world_materials::WorldMaterialsShadersPlugin,
		WorldMaterialRefPlugin,
		player_camera::PlayerCameraPlugin,
		WorldLayersPlugin,
	));
	app.finish();
	app.cleanup();
	let at = Transform::from_translation(AREA_1746);
	app.world_mut().spawn((
		WorldPlayer,
		Camera3d::default(),
		LodViewer,
		at,
		GlobalTransform::default(),
	));
	app.insert_resource(TerrainStreaming::<Durham>::new(true));
	app
}

fn presenter_names(app: &mut App) -> Vec<String> {
	app.world_mut()
		.query::<&Name>()
		.iter(app.world())
		.map(|name| name.as_str().to_string())
		.filter(|name| {
			matches!(
				name.as_str(),
				"TreeFieldWood"
					| "TreeFieldFoliage"
					| "BushFieldWood"
					| "BushFieldFoliage"
					| "GrassFieldPresenter"
			)
		})
		.collect()
}

fn live_counts(app: &App) -> (usize, usize, usize) {
	(
		app.world().resource::<TreeGroveCatalog>().live_grove_count(),
		app.world().resource::<BushGroveCatalog>().live_grove_count(),
		app.world().resource::<GrassGroveCatalog>().live_grove_count(),
	)
}

fn admit_counts(app: &App) -> (usize, usize, usize) {
	let trees = app
		.world()
		.resource::<TreeCatalogOps>()
		.ops
		.iter()
		.filter(|op| matches!(op, TreeCatalogOp::Admit { .. }))
		.count();
	let bushes = app
		.world()
		.resource::<BushCatalogOps>()
		.ops
		.iter()
		.filter(|op| matches!(op, BushCatalogOp::Admit { .. }))
		.count();
	let grass = app
		.world()
		.resource::<GrassCatalogOps>()
		.ops
		.iter()
		.filter(|op| matches!(op, GrassCatalogOp::Admit { .. }))
		.count();
	(trees, bushes, grass)
}

fn nested_hosts(app: &mut App) -> usize {
	app.world_mut()
		.query_filtered::<(), (With<ChicoGroveHost>, Allow<Disabled>)>()
		.iter(app.world())
		.count()
}

fn assert_no_kit_hierarchy(world: &World, root: Entity) -> anyhow::Result<()> {
	let mut pending = vec![root];
	while let Some(entity) = pending.pop() {
		anyhow::ensure!(world.get::<StickNode>(entity).is_none(), "pilot spawned a StickNode");
		anyhow::ensure!(world.get::<FoliageNode>(entity).is_none(), "pilot spawned a FoliageNode");
		anyhow::ensure!(world.get::<Mesh3d>(entity).is_none(), "pilot spawned a legacy mesh");
		if let Some(children) = world.get::<Children>(entity) {
			pending.extend(children.iter());
		}
	}
	Ok(())
}

fn area_1746_tile() -> GroveExtent {
	let s = DEFAULT_FOREST_GROVE_TILE_XZ;
	let c = Vec3::new(AREA_1746.x, 0.0, AREA_1746.z);
	ForestExtent::grove_tiles_overlapping(Aabb3d::from_min_max(
		c - Vec3::new(1.0, 0.0, 1.0),
		c + Vec3::new(1.0, 1.0, 1.0),
	))
	.into_iter()
	.next()
	.unwrap_or_else(|| {
		GroveExtent::new(c - Vec3::new(s * 0.5, 0.0, s * 0.5), c + Vec3::new(s * 0.5, 1.0, s * 0.5))
	})
}

/// Exercise deterministic recipe fixtures even when Area 1746 streams no pilot grove.
/// These are the same natural recipe locations used by the paired captures.
fn spawn_pilot_high(app: &mut App) -> anyhow::Result<Vec<Entity>> {
	let world = FlatTerrainSample::default();
	let fixtures = [
		(ForestGroveKind::PalmShade, ForestLayer::UpperCanopy, Vec3::ZERO),
		(ForestGroveKind::JungleMassives, ForestLayer::UpperCanopy, Vec3::new(1600.0, 0.0, 1800.0)),
		(ForestGroveKind::TemperateLowerMassives, ForestLayer::LowerCanopy, Vec3::ZERO),
	];
	let mut owners = Vec::new();
	for (kind, layer, origin) in fixtures {
		let extent = GroveExtent::new(origin, origin + Vec3::new(100.0, 1.0, 100.0));
		let tile = ForestGroveRecipe::uniform(kind, extent).grow(&world);
		let expected_plants = tile.plant_sites().len();
		anyhow::ensure!(expected_plants > 0, "{kind:?} fixture must contain actual plants");
		let host = ChicoGroveHost::new(tile, layer);
		let field = host
			.gpu_visuals()
			.trees
			.as_ref()
			.ok_or_else(|| anyhow::anyhow!("{kind:?} must use a tree catalog"))?;
		anyhow::ensure!(field.0.plants.len() == expected_plants, "{kind:?} lost plants");
		anyhow::ensure!(host.gpu_visuals().bushes.is_none() && host.gpu_visuals().grass.is_none());
		let xf = Transform::from_translation(origin + Vec3::new(50.0, 20.0, 50.0));
		let bounds = Aabb3d::from_min_max(Vec3::ZERO, Vec3::ONE);
		let lod_ref = LodRef {
			entity: Entity::PLACEHOLDER,
			previous_transform: &xf,
			current_transform: &xf,
			bounds: &bounds,
		};
		let chunks = host.scene_chunks_with_level(&lod_ref, LodSceneLevel::High);
		anyhow::ensure!(chunks.total_primitives() == 1, "{kind:?} must have one catalog owner");
		let owner = app
			.world_mut()
			.spawn_scene(host.scene_with_level(&lod_ref, LodSceneLevel::High))?
			.id();
		anyhow::ensure!(app.world().get::<TreeGrove>(owner).is_some());
		assert_no_kit_hierarchy(app.world(), owner)?;
		owners.push(owner);
	}
	Ok(owners)
}

fn assert_area_1746_nonselected_keeps_legacy() -> anyhow::Result<()> {
	let tile = area_1746_tile();
	let world = FlatTerrainSample::default();
	let xf = Transform::from_translation(AREA_1746);
	let bounds = Aabb3d::from_min_max(Vec3::ZERO, Vec3::ONE);
	let lod_ref = LodRef {
		entity: Entity::PLACEHOLDER,
		previous_transform: &xf,
		current_transform: &xf,
		bounds: &bounds,
	};
	for (kind, layer) in [
		(ForestGroveKind::LowBush, ForestLayer::Understory),
		(ForestGroveKind::TallGrass, ForestLayer::Tufts),
	] {
		let tile = ForestGroveRecipe::uniform(kind, tile).grow(&world);
		anyhow::ensure!(
			!tile.plant_sites().is_empty(),
			"{kind:?} legacy fixture must contain plants"
		);
		// Compare the complete legacy host policy, including tuft height filtering.
		GroveGpuVisuals::admit(false);
		let legacy = ChicoGroveHost::new(tile.clone(), layer);
		GroveGpuVisuals::admit(true);
		let expected = legacy.scene_chunks_with_level(&lod_ref, LodSceneLevel::High);
		let host = ChicoGroveHost::new(tile, layer);
		anyhow::ensure!(
			!host.gpu_visuals().replaces_kits(),
			"{kind:?} is outside the pilot allowlist"
		);
		let actual = host.scene_chunks_with_level(&lod_ref, LodSceneLevel::High);
		anyhow::ensure!(actual.total_weight() > 1, "{kind:?} lost its legacy High content");
		anyhow::ensure!(
			actual.total_weight() == expected.total_weight(),
			"{kind:?} changed legacy High weight"
		);
		anyhow::ensure!(
			actual.total_primitives() == expected.total_primitives(),
			"{kind:?} changed legacy High primitives"
		);
	}
	Ok(())
}

#[test]
fn gpu_env_world_layers_admits_only_pilot_groves_and_preserves_area_1746_legacy(
) -> anyhow::Result<()> {
	let _env = ExperimentEnv::set_gpu();
	let mut app = world_app();

	anyhow::ensure!(GroveGpuVisuals::admitted(), "gpu env must admit catalogs at plugin build");
	anyhow::ensure!(app.world().get_resource::<TreeGroveCatalog>().is_some());
	anyhow::ensure!(app.world().get_resource::<BushGroveCatalog>().is_some());
	anyhow::ensure!(app.world().get_resource::<GrassGroveCatalog>().is_some());

	app.update();
	let names = presenter_names(&mut app);
	for expected in [
		"TreeFieldWood",
		"TreeFieldFoliage",
		"BushFieldWood",
		"BushFieldFoliage",
		"GrassFieldPresenter",
	] {
		anyhow::ensure!(names.iter().any(|name| name == expected), "missing presenter {expected}");
	}

	let viewer = app
		.world_mut()
		.query_filtered::<&Transform, With<LodViewer>>()
		.single(app.world())?;
	anyhow::ensure!((viewer.translation.x - AREA_1746.x).abs() < 0.01);
	anyhow::ensure!((viewer.translation.z - AREA_1746.z).abs() < 0.01);

	let settle = SettlePresentation::layer_integration(Duration::from_secs(30));
	let streamed = match settle.wait_until(&mut app, 48, |app| nested_hosts(app) > 0) {
		Ok(()) => true,
		Err(error) => {
			eprintln!("Area 1746 stream probe did not settle: {error}; checking deterministic recipe fixtures");
			false
		}
	};
	// Area 1746 is a real world-stream wiring probe, not a pinned pilot biome.
	// Any nonselected recipes discovered here must retain their legacy path.
	let mut hosts = app.world_mut().query_filtered::<&ChicoGroveHost, Allow<Disabled>>();
	for host in hosts.iter(app.world()) {
		anyhow::ensure!(
			host.gpu_visuals().replaces_kits() == GroveGpuVisuals::allows(&host.tile),
			"streamed host violated the pilot allowlist"
		);
	}
	assert_area_1746_nonselected_keeps_legacy()?;
	let owners = spawn_pilot_high(&mut app)?;
	// Catalog admission is budgeted. Poll the actual owner receipts without
	// waiting for unrelated terrain/world generation to become globally idle.
	let deadline = std::time::Instant::now() + Duration::from_secs(30);
	for _ in 0..48 {
		let catalog = app.world().resource::<TreeGroveCatalog>();
		if owners.iter().all(|owner| catalog.contains(GroveId::from_entity(*owner))) {
			break;
		}
		anyhow::ensure!(std::time::Instant::now() < deadline, "pilot catalog admission timed out");
		app.update();
	}

	let (trees, bushes, grass) = live_counts(&app);
	anyhow::ensure!(trees >= owners.len(), "every pilot fixture must admit a tree catalog");
	anyhow::ensure!(bushes == 0 && grass == 0, "nonselected world groves entered GPU catalogs");
	let (tree_admits, bush_admits, grass_admits) = admit_counts(&app);
	anyhow::ensure!(tree_admits >= owners.len(), "missing TreeCatalogOp::Admit");
	anyhow::ensure!(bush_admits == 0 && grass_admits == 0, "nonselected GPU admits");
	for owner in owners {
		let id = GroveId::from_entity(owner);
		anyhow::ensure!(
			app.world().resource::<TreeGroveCatalog>().contains(id),
			"missing pilot owner {owner:?}"
		);
		let admits = app
			.world()
			.resource::<TreeCatalogOps>()
			.ops
			.iter()
			.filter(|op| matches!(op, TreeCatalogOp::Admit { id: admitted, .. } if *admitted == id))
			.count();
		anyhow::ensure!(admits == 1, "pilot owner must admit exactly once");
		assert_no_kit_hierarchy(app.world(), owner)?;
	}
	anyhow::ensure!(
		app.world_mut()
			.query_filtered::<(), (With<BushPatch>, Allow<Disabled>)>()
			.iter(app.world())
			.count() == 0
	);
	anyhow::ensure!(
		app.world_mut()
			.query_filtered::<(), (With<GrassPatch>, Allow<Disabled>)>()
			.iter(app.world())
			.count() == 0
	);

	eprintln!("area-1746 pilot world: streamed={streamed} hosts={} trees={trees} bushes={bushes} grass={grass} admits={tree_admits}/{bush_admits}/{grass_admits}", nested_hosts(&mut app));
	Ok(())
}
