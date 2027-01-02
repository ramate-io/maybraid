//! The world's layer stack: terrain, urbanization, vegetation, mobs and
//! furnishing and language, generated on the shared HCSG runtime and presented around the
//! viewer while Discovery streams.

use barking::{
	BarkingPresentationPlugin, HomeostaticMobLifecycle, HomeostaticMobSystems,
	HomeostaticMobsPlugin, MobNeighborhood, MobScenePresentationPlugin,
};
use bevy::prelude::*;
use bikanwarda_encounter::BossEncounterPresentationPlugin;
use chico::{BumpOutPresentationPlugin, BumpOutRing, ChicoPresentationPlugin, GroveNeighborhood};
use durham::{
	BackgroundStream, Durham, DurhamWorldPlugin, FarStream, NearStream, StreamPresentationPlugin,
	StreamRing, Water,
};
use geneva::{GenevaPlugin, LanguageNeighborhood};
use layer_stack::{ActiveGenerationMode, GenerationModePlugin};
use lod::hcsg::{
	register_session_seed, request_hcsg_session_restart, HcsgBoundsPlugin, HcsgSessionRestarted,
};
use maputo::{FurnitureNeighborhood, MaputoPresentationPlugin};
use maybraid_game_mode_discover::{Discovery, InDiscovery};
use maybraid_session::{SessionCapabilities, SessionCapabilitySystems};
use richmond::{
	AuthoredDevelopments, BuiltPresentationPlugin, DevelopmentNeighborhood, PaddedTerrain,
	RichmondConfig,
};
use terrain_layer_model::OnTerrain;
use terrain_layer_model::TerrainStreaming;
use terrain_rock_field::{Pending, RockExclusion, RockExclusions};
use urbanization_layer_model::Urbanization;
use vegetation_grass_field::GrassPartingOccluder;

type Ground = OnTerrain<Durham>;
type Urban = Urbanization<richmond::Richmond<Ground>>;

/// Wait for the same published surface Chico draws before accepting rocks.
/// A settlement can cut metres off the raw heightfield. Reserve the building
/// and the graded skirt even where the original ground happens to be level.
fn rock_exclusions(
	storage: &lod::hcsg::HcsgStorage,
	id: lod::gen::Id,
) -> Result<Option<RockExclusion>, Pending> {
	type Settlement = richmond::Settlement<Ground>;
	let padded = storage
		.try_entry::<PaddedTerrain<Ground>>(id)
		.map_err(|_| Pending::Busy)?
		.ok_or(Pending::Missing)?;
	// Freestanding buildings have vegetation clearings but no earthworks.
	// Even a terrain tile with zero pads may contain a porch or well.
	let terrain = padded.value;
	let settlements = if terrain.surface.pad_count == 0 {
		if terrain.district_clearings.is_empty() {
			return Ok(None);
		}
		Vec::new()
	} else {
		let ids = storage
			.try_overlapping::<Settlement>(padded.bounds)
			.map_err(|_| Pending::Busy)?;
		let sites = storage.try_entries::<Settlement>(&ids).map_err(|_| Pending::Busy)?;
		let settlements: Vec<_> = sites
			.into_iter()
			.flatten()
			.map(|e| e.value)
			.filter(|d| d.pad_complexes().next().is_some())
			.collect();
		if settlements.is_empty() {
			return Err(Pending::Missing);
		}
		settlements
	};
	Ok(Some(Box::new(move |block| {
		let radius = block.half.xz().length() + block.half.y * block.dip.sin().abs();
		touches_clearing(&terrain.district_clearings, block.center.xz(), radius)
			|| settlements
				.iter()
				.flat_map(|site| site.pad_complexes())
				.flat_map(|complex| &complex.pads)
				.any(|pad| pad.phi(block.center.xz()) <= radius + pad.index_pad())
	})))
}

fn touches_clearing(clearings: &[Rect], center: Vec2, radius: f32) -> bool {
	clearings
		.iter()
		.any(|lot| center.distance_squared(center.clamp(lot.min, lot.max)) <= radius * radius)
}

/// Stream `R`'s cells while Discovery streams.
type Ring<R> = InDiscovery<StreamRing<R>>;

/// The world seed every layer derives from.
const WORLD_SEED: u32 = 42;

/// Every world layer at world defaults.
///
/// Add after [`crate::WorldMaterialRefPlugin`], which installs the unique world
/// material resolver, and after `PlayerCameraPlugin`, since mob presentation
/// adds `PlayerPlugin` when missing.
pub struct WorldLayersPlugin;

impl Plugin for WorldLayersPlugin {
	fn build(&self, app: &mut App) {
		let richmond = RichmondConfig::world_defaults();
		let mut developments = richmond.development_config();
		// Hold Discovery terrain fixed while varying the city plan.
		developments.three_markets =
			std::env::var("MAYBRAID_THREE_MARKETS").ok().and_then(|s| s.parse().ok());
		developments.crown_of_the_ridge =
			std::env::var("MAYBRAID_CROWN_OF_THE_RIDGE").ok().and_then(|s| s.parse().ok());
		app.add_plugins((GenerationModePlugin::<Discovery>::initial(), DurhamWorldPlugin {
			seed: WORLD_SEED,
		}))
		.insert_resource(crate::poi::PaddedTerrainPoiGround)
		.insert_resource(RockExclusions(rock_exclusions))
		.insert_resource(terrain_rock_field::SandCover(|storage, xz| {
			let selection = storage.try_entry::<chico::ForestSelection>(lod::gen::Id::Universal)
				.map_err(|_| Pending::Busy)?
				.ok_or(Pending::Missing)?;
			let cover = selection.value.open_sand_at(xz);
			Ok(((cover - 0.82) / 0.18).clamp(0.0, 1.0))
		}))
		.add_systems(Update, update_durham_terrain_provider)
		.insert_resource(developments)
		.insert_resource(richmond.urbanization_selection())
		.init_resource::<AuthoredDevelopments>()
		.add_plugins((
			HcsgBoundsPlugin::<Ring<NearStream>>::default(),
			HcsgBoundsPlugin::<Ring<FarStream>>::default(),
			HcsgBoundsPlugin::<Ring<BackgroundStream>>::default(),
			HcsgBoundsPlugin::<InDiscovery<DevelopmentNeighborhood>>::default(),
			HcsgBoundsPlugin::<InDiscovery<GroveNeighborhood>>::default(),
			HcsgBoundsPlugin::<InDiscovery<BumpOutRing<NearStream>>>::default(),
			HcsgBoundsPlugin::<InDiscovery<BumpOutRing<FarStream>>>::default(),
			HcsgBoundsPlugin::<InDiscovery<BumpOutRing<BackgroundStream>>>::default(),
			HcsgBoundsPlugin::<InDiscovery<MobNeighborhood>>::default(),
			HcsgBoundsPlugin::<InDiscovery<FurnitureNeighborhood>>::default(),
			HcsgBoundsPlugin::<InDiscovery<LanguageNeighborhood>>::default(),
		))
		.add_plugins((
			StreamPresentationPlugin::<Ring<NearStream>, NearStream, PaddedTerrain<Ground>>::default(),
			StreamPresentationPlugin::<Ring<FarStream>, FarStream, PaddedTerrain<Ground>>::default(),
			StreamPresentationPlugin::<
				Ring<BackgroundStream>,
				BackgroundStream,
				PaddedTerrain<Ground>,
			>::default(),
			StreamPresentationPlugin::<Ring<NearStream>, NearStream, Water>::default(),
			StreamPresentationPlugin::<Ring<FarStream>, FarStream, Water>::default(),
			StreamPresentationPlugin::<Ring<BackgroundStream>, BackgroundStream, Water>::default(),
		))
		.add_plugins((
			BuiltPresentationPlugin::<InDiscovery<DevelopmentNeighborhood>, Ground>::default(),
			ChicoPresentationPlugin::<InDiscovery<GroveNeighborhood>, Urban>::default(),
			terrain_rock_field::RockFieldPlugin,
			BumpOutPresentationPlugin::<
				InDiscovery<BumpOutRing<NearStream>>,
				NearStream,
				Urban,
			>::default(),
			BumpOutPresentationPlugin::<
				InDiscovery<BumpOutRing<FarStream>>,
				FarStream,
				Urban,
			>::default(),
			BumpOutPresentationPlugin::<
				InDiscovery<BumpOutRing<BackgroundStream>>,
				BackgroundStream,
				Urban,
			>::default(),
			MaputoPresentationPlugin::<InDiscovery<FurnitureNeighborhood>, Urban>::default(),
			BarkingPresentationPlugin::<InDiscovery<MobNeighborhood>, Urban>::default(),
			MobScenePresentationPlugin,
			HomeostaticMobsPlugin::<world_player::Player>::default(),
			GenevaPlugin::<InDiscovery<LanguageNeighborhood>, Urban>::default(),
			// Boss encounter presentation on the near stream (HCSG generation and scene spawning)
			BossEncounterPresentationPlugin::<Ring<NearStream>>::default(),
		))
		.add_systems(
			Update,
			sync_homeostatic_lifetime
				.after(SessionCapabilitySystems)
				.after(HcsgSessionRestarted)
				.before(terrain_rock_field::RockSystems)
				.before(HomeostaticMobSystems::Lifecycle),
		)
		.add_systems(
			OnEnter(ActiveGenerationMode::of::<Discovery>()),
			request_hcsg_session_restart,
		);
		// Richmond registers the embedded urban surface shader before the
		// district material extension requests it from the asset server.
		if app.get_sub_app(bevy::render::RenderApp).is_some() {
			app.add_plugins(crate::quarters::lod::DistrictPlugin);
		}
		if app.is_plugin_added::<vegetation_grass_field::GrassFieldPlugin>() {
			app.add_systems(Update, part_grass_around_player);
		}
		if app.world().contains_resource::<chico::grove_physics::GrovePhysicsStats>() {
			app.add_systems(PreUpdate, track_grove_actors);
		}
		register_session_seed(app, reset_homeostatic_session);
	}
}

// Physics follows the bodies that can interact with trees, even offscreen.
fn track_grove_actors(
	mut commands: Commands,
	actors: Query<
		Entity,
		(
			Or<(Added<world_player::Player>, Added<mob_characters::CharacterSceneRecipe>)>,
			Without<chico::grove_physics::GroveActor>,
		),
	>,
) {
	for entity in &actors {
		commands
			.entity(entity)
			.try_insert((chico::grove_physics::GroveActor, terrain_rock_field::RockActor));
	}
}

// Parting is purely visual. Do not add collision shapes to the grass or
// change a character's existing physics capsule.
fn part_grass_around_player(
	mut commands: Commands,
	players: Query<Entity, (Added<world_player::Player>, Without<GrassPartingOccluder>)>,
) {
	for entity in &players {
		commands.entity(entity).try_insert(GrassPartingOccluder::character());
	}
}

fn reset_homeostatic_session(mut lifecycle: ResMut<HomeostaticMobLifecycle>) {
	lifecycle.request_reset();
}

/// Installed participation owns population lifetime. Pause only suspends input,
/// and deliberately does not uninstall these capabilities.
fn sync_homeostatic_lifetime(
	session: Option<Res<SessionCapabilities>>,
	streaming: Res<TerrainStreaming<Durham>>,
	mode: Res<State<ActiveGenerationMode>>,
	mut lifecycle: ResMut<HomeostaticMobLifecycle>,
	rocks: Option<ResMut<terrain_rock_field::RockSettings>>,
) {
	let installed = session
		.as_deref()
		.is_none_or(|session| session.gameplay().is_installed() && session.streaming_enabled());
	let enabled = installed && streaming.enabled && mode.get().is::<Discovery>();
	if let Some(mut rocks) = rocks {
		rocks.active = enabled;
	}
	if lifecycle.enabled != enabled {
		lifecycle.enabled = enabled;
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use barking::homeostatic::reset_homeostatic_mobs;
	use barking::{HomeostaticCellIndex, HomeostaticMob, PlayerHomeostaticCell};
	use damage::Health;
	use maybraid_controllers_core::InputRouter;
	use maybraid_session::WorldGameplayEnabled;
	use mob_intelligence::{MemberOf, Mob};

	#[test]
	fn rocks_respect_the_clearance_around_an_ungraded_well() {
		let well = [Rect::from_center_size(Vec2::ZERO, Vec2::splat(11.))];
		assert!(touches_clearing(&well, Vec2::new(7., 0.), 2.));
		assert!(!touches_clearing(&well, Vec2::new(7., 7.), 2.));
		assert!(!touches_clearing(&[], Vec2::ZERO, 8.));
	}

	#[test]
	fn pause_keeps_population_but_home_retires_it_with_the_player_still_present(
	) -> anyhow::Result<()> {
		let mut app = App::new();
		app.add_plugins(MinimalPlugins)
			.insert_resource(TerrainStreaming::<Durham>::new(true))
			.insert_resource(State::new(ActiveGenerationMode::of::<Discovery>()))
			.init_resource::<HomeostaticMobLifecycle>()
			.insert_resource(PlayerHomeostaticCell {
				current: Some(HomeostaticCellIndex(0, 0)),
				generation: 1,
			})
			.add_systems(Update, (sync_homeostatic_lifetime, reset_homeostatic_mobs).chain())
			.add_observer(barking::hcsg::retire_members_with_their_mob);
		// This installs the actual shared worker/session/late-retirement runtime.
		register_session_seed(&mut app, reset_homeostatic_session);
		let mut session = SessionCapabilities::default();
		session.install_play(true);
		app.insert_resource(session);
		let player = app.world_mut().spawn(world_player::Player).id();
		let host = app.world_mut().spawn(Mob::new(12.0)).id();
		app.world_mut().entity_mut(host).insert(HomeostaticMob {
			home_cell: HomeostaticCellIndex(0, 0),
			mob_entity: host,
			generation: 1,
		});
		let health = Health { current: 37.0, max: 100.0 };
		let body = app.world_mut().spawn((MemberOf { mob: host, slot: 0 }, health)).id();
		let mut router = InputRouter::default();
		for paused in [false, true, false] {
			router.set_paused(paused);
			let session = *app.world().resource::<SessionCapabilities>();
			assert!(session.streaming_enabled());
			assert_eq!(session.gameplay_enabled(&router), !paused);
			app.insert_resource(WorldGameplayEnabled(session.gameplay_enabled(&router)));
			app.update();
			assert!(app.world().get_entity(host).is_ok());
			assert_eq!(app.world().get::<Health>(body), Some(&health));
		}
		app.world_mut().resource_mut::<SessionCapabilities>().install_menu_shell();
		assert!(!app.world().resource::<SessionCapabilities>().streaming_enabled());
		app.update();
		assert!(app.world().get_entity(player).is_ok());
		assert!(app.world().get_entity(host).is_err());
		assert!(app.world().get_entity(body).is_err());
		assert_eq!(app.world().resource::<PlayerHomeostaticCell>().current, None);
		Ok(())
	}
}

/// Update Durham-backed published terrain height provider.
///
/// Runs each frame to keep the provider synchronized with Durham terrain state.
/// The closure captures cloned terrain resources, avoiding any unsafe World access.
fn update_durham_terrain_provider(
	mut commands: Commands,
	hcsg_storage: Res<lod::hcsg::HcsgStorage>,
	layout: Res<durham::TerrainCellLayout>,
) {
	use crate::terrain_query::PublishedTerrainHeight;
	use durham::SharedTerrainStorage;

	// Clone the resources (both are cheaply cloneable: HcsgStorage is Arc-wrapped)
	let storage_clone = (*hcsg_storage).clone();
	let layout_clone = (*layout).clone();

	// Create closure that captures cloned resources (no unsafe code needed)
	let provider = PublishedTerrainHeight(Box::new(move |xz: Vec2| -> Option<f32> {
		// Query published padded terrain first (same logic as terrain_height_at)
		type Ground = terrain_layer_model::OnTerrain<durham::Durham>;
		match richmond::PaddedTerrain::<Ground>::published_height_at(&storage_clone, xz.x, xz.y) {
			Ok(Some(height)) => return Some(height),
			Ok(None) => {}
			Err(_) => return None,
		}
		// Fall back to Durham's composed surface (raw terrain without pads)
		storage_clone.try_composed_height_at(&layout_clone, xz.x, xz.y).ok().flatten()
	}));

	commands.insert_resource(provider);
}
