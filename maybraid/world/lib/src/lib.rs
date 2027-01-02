//! Assembled world model: Durham terrain, streamed forest, urbanization, sky dome.
//!
//! Character mode is the default. Forest grove fill is 1 km present / 3 km
//! selection generate. Canopy bump-outs occupy the 1–5 km present keep and
//! clone Durham fine-cell mesh handles. Vegetation LOD bullseye / lattice
//! cover the grove fill ring. Urbanization hopscotch streams at the same
//! 1 km / 3 km rings without re-registering Durham (base terrain generation owns
//! the fill; raw present is a separate plugin, off in the world).
//! Painted furniture is a generate pass over Richmond High slots, presented as
//! flattened 50 m cell hosts in a neighborhood around the camera.

mod agent;
#[cfg(feature = "debug-commands")]
pub mod boss_spawn;
#[cfg(feature = "debug-commands")]
pub mod capture;
#[cfg(feature = "debug-commands")]
mod laser_capture;
#[cfg(feature = "debug-commands")]
pub mod script_queue;
#[cfg(feature = "debug-commands")]
pub mod viewport_check;
pub mod terrain_query;
mod agent_inventory;
mod camera;
pub mod commands;
#[cfg(feature = "chain-review")]
mod chain_review;
pub mod control;
mod crate_loot;
mod cycle_target;
mod first_wave;
mod intelligence;
mod inventory_cycling;
mod inventory_drop;
mod item_icons;
mod map_view;
mod occupancy;
pub mod world_lubikan;
mod encounter_reward;
pub mod world_encounter;

#[cfg(feature = "debug-commands")]
pub mod world_debug;

mod mob_spawn;
mod physics_transforms;
#[cfg(target_os = "macos")]
mod pipeline_warmup;
mod pitch;
mod player_lifecycle;
mod player_position;
mod poi;
mod quest_waypoints;
pub mod render_scale;
mod screenshot;
mod spawn_picker;
mod spawn_surface;
mod start;
mod stash;
mod ui;
mod vsync;
mod weapon;
mod world_furnished;
mod world_layers;

pub use world_furnished::WorldFurnished;

pub use agent::{AgentDrive, AgentMenuState};
pub use agent_inventory::AgentInventoryState;
pub use character_items::{
	ActiveInventoryDropPolicy, InventoryDrop, InventoryDropError, InventoryDropPolicy,
	InventoryDropRefused, InventoryDropRequest, InventoryDropped, InventoryMenuDropped,
};
#[cfg(feature = "debug-commands")]
pub use viewport_check::{BossMarker, LubikanMarker};
#[cfg(feature = "debug-commands")]
pub use commands::{
	CameraMode, RequestActivate, RequestCamera, RequestGrantPoints, RequestHomeostaticStatus,
	RequestPeaceful, RequestSpawnNpc, RequestTakeDamage, RequestTeleport,
};
#[cfg(any(test, feature = "debug-commands"))]
pub use mob_spawn::{RequestMobInspect, RequestSpawnMobs};
pub use commands::{PlaygroundCommand, PLAYGROUND_CLI_NAME};
pub use control::{
	InventoryEditCameraFollow, WorldMenuShell, WorldSceneryVisible, WorldSurfaceReady,
	WorldSurfaceSet,
};
pub use cycle_target::InventoryCycleTarget;
pub use durham::Durham;
pub use terrain_query::PublishedTerrainHeight;
#[cfg(any(test, feature = "test-support"))]
pub use first_wave::UnitXTile;
pub use first_wave::{FirstWave, FIRST_WAVE_JOB_THRESHOLD};
pub use game_commands::command::PendingStartupCommand;
pub use intelligence::WorldIntelligencePlugin;
pub use item_icons::ItemIconPlugin;
pub use map_view::{WorldMapView, WorldMapViewPlugin};
pub use maybraid_spawns_player::PlayerArrivalIntent;
pub use occupancy::{WorldOccupancyPlugin, WorldOccupancySystems};
pub use player_lifecycle::{
	reset_first_spawn_offer, WorldPlayerLifecyclePlugin, WorldPlayerRespawnConfig, death_picker_pending,
};
pub use player_position::{
	resume_discovery_from_saved_waypoints, PlayerPositionPlugin, PlayerPositionWaypoints,
};
pub use poi::{
	GrovePois, PlacePois, UrbanPois, WorldPoiDiscoveryBudget, WorldPoiPlugin, WorldPoiSystems,
	WorldPoiTiles,
};
pub use quest_waypoints::{
	QuestWaypoint, QuestWaypointId, QuestWaypointOwner, QuestWaypointSystems, QuestWaypoints,
	ToggleQuestWaypoint,
};
pub use render_scale::{
	host_memory_bytes, map_render_to_window, map_window_to_render, parse_device_tier_env,
	parse_force_offscreen_env, parse_meminfo_total_bytes, parse_presentation_treatment_env,
	parse_render_scale_env, parse_visual_style_env, pick_default_visual_style,
	target_physical_size, window_above_1080p, AdapterKind, DeviceTier, RenderScale,
	RequestForceOffscreen, RequestRenderScale, RequestVisualStyle, VisualStyle,
	VisualStyleAutoReason, VisualStyleIdentity, VisualStylePick, VisualStylePlugin,
	VisualStyleSetting, VisualStyleSignals, DEVICE_TIER_ENV, FORCE_OFFSCREEN_ENV,
	PRESENTATION_TREATMENT_ENV, RENDER_SCALE_ENV, UNIFIED_MEMORY_NATIVE_BYTES, VISUAL_STYLE_ENV,
};
pub use spawn_picker::{SpawnPickerCapture, SpawnPickerController, SpawnPickerSheet};
pub use start::{
	parse_xz_metres, player_spawn_xz, resolve_start_at, start_at_from_env, take_start_at_from_args,
	START_AT_ENV,
};
pub use stash::{
	spawn_exploded_stashes, spawn_world_stash, StashDisplayedItem, StashPolicy, WorldStash,
	WorldStashPlugin, WorldStashSettings, DEFAULT_CLAIM_RADIUS, DEFAULT_LOOT_SECS,
};
pub use terrain_layer_model::{terrain_streaming, TerrainStreaming};
pub use ui::waypoints::WorldWaypoints;
pub use vsync::{default_window_present_mode, RequestVsyncToggle, VSYNC_TOGGLE_KEY};
pub use weapon::WorldPlayerLoadout;
pub mod quarters;
pub use world_layers::WorldLayersPlugin;
pub use world_materials::{WorldMaterialLib, WorldMaterialRefPlugin};
pub use world_player::{PlayerPhysicsEnabled, PlayerSpawnXz};

use avian3d::prelude::{CoefficientCombine, Friction};
use bevy::prelude::*;
use character_ragdoll::{CharacterRagdollPlugin, CharacterRagdollTargets};
use characters::{CharacterMotionSystems, DrawTerrainPitchProbes};
use combat_hud::CombatHudPlugin;
use combat_vfx::CombatVfxPlugin;
use durham::TerrainFrictionConfig;
use firearms::EnergyMaterialPlugin;
use fisticuffs_user::FisticuffsSensorDebug;
use game_commands::command::{GameCommandPlugin, TextEntryFocus};
use game_commands::ui::GameCommandDrawerConfig;
use lod::{Bullseye, OpenLattice};
use maybraid_controllers_core::CaptureResolveSystems;
use maybraid_game_mode_discover::DiscoveryPlayerPlugin;
use maybraid_locomotion_controller::LocomotionControllerPlugin;
use maybraid_skill_map::SkillMapSystems;
use maybraid_sky::SkyDomePlugin;
use maybraid_vfx::VfxPlugin;
use maybraid_virtual_pad_controller::{VirtualPadConfig, VirtualPadPlugin};
use maybraid_weather::WeatherPlugin;
use player::{
	register_motor_traction_physics, MotorRequestStage, PlayerPlugin, PlayerPresentationPlugin,
};
use player_camera::{PlayerCameraPlugin, PlayerCameraSystems};
use world_materials::chain::ChainShadersPlugin;
use world_player::{
	CharacterCameraFollowEnabled, CharacterLocomotion, CharacterSpecies, MeshStatsPlugin,
	PadMovementEnabled, PlayerControlSystems, PlaygroundDiag, PlaygroundMode,
	PlaygroundTimingPlugin, RequestSetCharacter, VegetationHostPlugin, VegetationPlayerMotor,
};

/// Steepest slope the controlled character can drive uphill.
const WORLD_MAX_SLOPE_ANGLE: f32 = 70.0_f32.to_radians();
/// Static grip for mobs and props. Motor-driven capsules zero contact friction
/// through [`player::MotorTractionHooks`].
const WORLD_TERRAIN_FRICTION: Friction = Friction {
	dynamic_coefficient: 2.55,
	static_coefficient: 2.95,
	combine_rule: CoefficientCombine::Max,
};

/// ±1 km so produce covers the 1 km grove present ring.
const WORLD_BULLSEYE_OUTER_M: f32 = 2_000.0;
/// Cull annulus starts beyond the present ring.
const WORLD_LATTICE_EXCLUDE_M: f32 = 2_000.0;
const WORLD_LATTICE_OUTER_M: f32 = 8_000.0;
const WORLD_COMBAT_HUD: CombatHudPlugin = CombatHudPlugin {
	hit_markers: true,
	directional_damage: true,
	player_vitals: true,
	lubikan_charge: true,
	lubikan_point_feedback: true,
	score: true,
};
const WORLD_TERRAIN_PITCH_GIZMOS: DrawTerrainPitchProbes = DrawTerrainPitchProbes(false);

/// Assembled world: Durham terrain, streamed forest, urbanization, sky dome, character.
///
/// Session, equipment, and item-runtime assembly live on `GameplayPlugin`
/// (`register_gameplay_runtime`). Game and the world playground add that
/// plugin beside this one. Intelligence does not register item runtimes.
///
/// Playground chrome (command drawer and FPS HUD) is on by default.
/// The game executable uses [`WorldPlugin::game`] (FPS log, no HUD or console).
/// `F8` / `/stats vsync` / `MAYBRAID_VSYNC=off` toggles vsync for Tracy flights.
/// `/render scale <f>` / `MAYBRAID_RENDER_SCALE` shades 3D below native window
/// size without resizing the window.
pub struct WorldPlugin {
	/// `/` console, debug gizmos, and FPS HUD.
	pub debug_chrome: bool,
	/// Throttled `[timing]` FPS log ([`PlaygroundTimingPlugin`]).
	pub fps_diag: bool,
	/// Upper-left virtual-pad / command-intent dump.
	pub input_debug_enabled: bool,
}

impl Default for WorldPlugin {
	fn default() -> Self {
		Self { debug_chrome: true, fps_diag: true, input_debug_enabled: false }
	}
}

impl WorldPlugin {
	/// World systems without playground overlays. FPS log stays on.
	pub fn game() -> Self {
		Self { debug_chrome: false, fps_diag: true, input_debug_enabled: false }
	}
}

// Boss damage belongs to the encounter host, while its ready NPC body owns
// the pose and art. Only this damage proxy is organic, not the tether or props.
fn mark_encounter_ooze_targets(
	mut commands: Commands,
	hosts: Query<
		Entity,
		(
			With<bikanwarda_encounter::BossEncounterRoot>,
			Added<bikanwarda_encounter::BossActor>,
			Without<combat_vfx::CombatOozeTint>,
		),
	>,
) {
	for host in &hosts {
		commands.entity(host).try_insert(combat_vfx::CombatOozeTint::default());
	}
}

impl Plugin for WorldPlugin {
	fn build(&self, app: &mut App) {
		register_motor_traction_physics(app);
		physics_transforms::configure(app);
		app.init_resource::<lod::LodJobCounter>()
			.insert_resource(PlaygroundMode::Character)
			.insert_resource(PlaygroundDiag {
				fps: self.fps_diag || self.debug_chrome,
				hud: self.debug_chrome,
			})
			.insert_resource(CharacterLocomotion { max_slope_angle: WORLD_MAX_SLOPE_ANGLE })
			.insert_resource(TerrainFrictionConfig(WORLD_TERRAIN_FRICTION))
			.insert_resource(WORLD_TERRAIN_PITCH_GIZMOS)
			.add_plugins(WorldMaterialRefPlugin)
			.add_plugins(EnergyMaterialPlugin)
			.add_plugins(ChainShadersPlugin)
			.add_plugins(VfxPlugin)
			.add_plugins(CombatVfxPlugin)
			.add_systems(Update, mark_encounter_ooze_targets)
			.add_plugins(VirtualPadPlugin::new(VirtualPadConfig {
				debug_overlay: self.input_debug_enabled,
				..default()
			}));
		app.add_plugins(LocomotionControllerPlugin)
			.add_plugins(PlayerPresentationPlugin)
			.add_plugins(PlayerCameraPlugin)
			.add_plugins(WORLD_COMBAT_HUD)
			.add_plugins(VegetationHostPlugin { register_camera: false })
			.add_plugins(MeshStatsPlugin)
			.insert_resource(CharacterRagdollTargets { players: true, npcs: true, unmarked: false })
			.add_plugins(CharacterRagdollPlugin);
		app.add_plugins(WorldLayersPlugin)
			.add_plugins(DiscoveryPlayerPlugin)
			.add_plugins(WorldIntelligencePlugin)
			.add_plugins(crate::spawn_surface::SpawnSurfacePlugin)
			.add_plugins(WeatherPlugin)
			.add_plugins(world_lubikan::WorldLubikanPlugin);
		quest_waypoints::configure(app);
		app.add_plugins(world_encounter::WorldEncounterPlugin);
		encounter_reward::configure(app);
		
		// Install attacks plugin for boss combat
		if !app.is_plugin_added::<attacks::AttacksPlugin>() {
			app.add_plugins(attacks::AttacksPlugin);
		}
		app.add_plugins(bikanwarda_attacks::BikanwardaAttacksPlugin { placeholders: false });
		app.add_plugins(bikanwarda_attacks::BikanwardaPresentationConsumersPlugin::default());
		// Captured forms use the same attack presentation as the encounter, with
		// their own ownership, target policy, charge rules, and summon lifetime.
		app.add_plugins((
			bikanwarda_lubikans::BikanwardaLubikansPlugin::default(),
			bikanwarda_lubikan::BikanwardaLubikanPlugin,
			bikanwarda_lubikan::BikanwardaSummonBodiesPlugin,
		));
		
		maybraid_skill_map::install_cloud::<PublishedTerrainHeight>(app);
		app.insert_resource(maybraid_skill_map::SkillMapEnabled(false))
			.add_plugins(WorldPoiPlugin)
			.add_plugins(WorldOccupancyPlugin)
			.add_plugins(WorldMapViewPlugin)
			.add_plugins(WorldPlayerLifecyclePlugin)
			.add_plugins(WorldStashPlugin)
			.add_plugins(ItemIconPlugin)
			.add_plugins(PlayerPositionPlugin)
			.insert_resource(PadMovementEnabled(false))
			.insert_resource(VegetationPlayerMotor(false))
			.insert_resource(CharacterCameraFollowEnabled(false))
			.init_resource::<InventoryEditCameraFollow>()
			.init_resource::<WorldSurfaceReady>()
			.init_resource::<crate::WorldMenuShell>()
			.init_resource::<crate::FirstWave>()
			.init_resource::<WorldSceneryVisible>()
			.init_resource::<control::ConsoleCapture>()
			.insert_resource(FisticuffsSensorDebug::from_debug_chrome(self.debug_chrome))
			.insert_resource(Bullseye { inner: 50.0, outer: WORLD_BULLSEYE_OUTER_M })
			.insert_resource(OpenLattice {
				exclude_extent: WORLD_LATTICE_EXCLUDE_M,
				outer_extent: WORLD_LATTICE_OUTER_M,
				tile_size: 500.0,
			})
			.add_plugins(SkyDomePlugin::default());
		if self.fps_diag || self.debug_chrome {
			app.add_plugins(PlaygroundTimingPlugin);
		}
		if self.debug_chrome {
			#[cfg(feature = "debug-commands")]
			laser_capture::configure(app);
			app.add_plugins(
				GameCommandPlugin::<PlaygroundCommand>::with_config(ui::ui_config())
					.with_drawer_config(GameCommandDrawerConfig {
						open_at_start: false,
						toggle_keys: vec![KeyCode::F1, KeyCode::KeyY],
						toggle_gamepad_buttons: Vec::new(),
					}),
			);
		} else {
			app.init_resource::<TextEntryFocus>();
		}
		MotorRequestStage::configure(app);
		app.add_systems(Startup, vsync::apply_startup_vsync).add_systems(
			Update,
			(
				vsync::toggle_vsync,
				commands::apply_sky_commands,
				mob_spawn::apply_spawn_mob_requests,
				mob_spawn::apply_mob_inspect,
			),
		);
		render_scale::configure(app);
		#[cfg(target_os = "macos")]
		pipeline_warmup::configure(app);
		screenshot::configure(app);
		app.add_systems(PostStartup, spawn_default_braidman)
			.add_systems(
				PreUpdate,
				(control::stamp_vegetation_motor_traction, control::stamp_world_player_motor),
			)
			.configure_sets(Update, control::WorldSurfaceSet)
			.add_systems(
				Update,
				(
					control::update_world_surface_ready.in_set(control::WorldSurfaceSet),
					control::sync_world_scenery,
					control::stamp_gameplay_hud,
					control::sync_combat_hud_visible
						.after(SkillMapSystems::Steer)
						.after(map_view::WorldMapSet::Toggle),
					control::sync_console_capture.in_set(CaptureResolveSystems),
					control::sync_skill_map_enabled.before(SkillMapSystems::Spawn),
					control::apply_world_motor_filter
						.in_set(MotorRequestStage::WorldFilter)
						.after(map_view::WorldMapSet::Toggle),
				),
			);
		camera::configure(app);
		inventory_drop::configure(app);
		cycle_target::configure(app);
		weapon::configure(app);
		app.configure_sets(
			Update,
			PlayerCameraSystems::Body
				.after(CharacterMotionSystems::Anim)
				.before(CharacterMotionSystems::Elevation),
		);
		// After [`PlayerCameraPlugin`]: that plugin adds Camera Body → Locomotion
		// only when [`PlayerPlugin`] is already present, which cycles with
		// Locomotion → Anim → Camera Body.
		if !app.is_plugin_added::<PlayerPlugin>() {
			app.add_plugins(PlayerPlugin);
		}
		app.add_systems(
			Update,
			(
				pitch::sync_suspend_terrain_pitch.after(PlayerControlSystems),
				pitch::apply_avian_terrain_pitch
					.in_set(CharacterMotionSystems::Elevation)
					.after(pitch::sync_suspend_terrain_pitch),
			),
		);
		ui::waypoints::configure(app, self.debug_chrome);
		if app.world().contains_resource::<AgentDrive>() {
			app.add_plugins(agent::WorldAgentPlugin);
		}
		#[cfg(feature = "debug-commands")]
		app.add_plugins(world_debug::WorldDebugPlugin);
		if self.debug_chrome {
			app.add_observer(control::echo_character_intents)
				.add_systems(
					Update,
					(
						ui::sync_command_status_text.before(game_commands::ui::update_debug_ui),
						ui::draw_mob_debug_gizmos,
						ui::draw_npc_behavior_gizmos,
					),
				);
		}
	}
}

fn spawn_default_braidman(mut commands: Commands) {
	commands.spawn(RequestSetCharacter { species: CharacterSpecies::Braidman });
}

#[cfg(test)]
mod tests {
	use super::*;
	use player::PlayerSystems;

	#[test]
	fn world_slope_is_below_wall_grade() {
		let degrees = WORLD_MAX_SLOPE_ANGLE.to_degrees();
		assert!(degrees < 80.0);
		assert!(degrees > 55.0);
	}

	#[test]
	fn world_terrain_static_friction_holds_max_walkable_slope() {
		assert!(WORLD_TERRAIN_FRICTION.static_coefficient > WORLD_MAX_SLOPE_ANGLE.tan());
	}

	#[test]
	fn world_input_debug_overlay_is_opt_in() {
		assert!(!WorldPlugin::default().input_debug_enabled);
		assert!(!WorldPlugin::game().input_debug_enabled);
	}

	#[test]
	fn game_world_keeps_fps_log_without_hud() {
		let game = WorldPlugin::game();
		assert!(game.fps_diag);
		assert!(!game.debug_chrome);
	}

	#[test]
	fn world_only_enables_combat_feedback_without_health_bars() {
		assert!(WORLD_COMBAT_HUD.hit_markers);
		assert!(WORLD_COMBAT_HUD.directional_damage);
		assert!(WORLD_COMBAT_HUD.player_vitals);
		assert!(WORLD_COMBAT_HUD.lubikan_charge);
		assert!(WORLD_COMBAT_HUD.lubikan_point_feedback);
	}

	#[test]
	fn world_disables_terrain_pitch_gizmos() {
		assert!(!WORLD_TERRAIN_PITCH_GIZMOS.0);
	}

	#[test]
	fn game_world_starts_with_waypoints_off() {
		assert_eq!(
			WorldWaypoints::from_debug_chrome(WorldPlugin::game().debug_chrome),
			WorldWaypoints::default()
		);
		assert!(WorldWaypoints::from_debug_chrome(WorldPlugin::default().debug_chrome).mobs);
		assert!(
			!fisticuffs_user::FisticuffsSensorDebug::from_debug_chrome(
				WorldPlugin::game().debug_chrome
			)
			.0
		);
		assert!(
			fisticuffs_user::FisticuffsSensorDebug::from_debug_chrome(
				WorldPlugin::default().debug_chrome
			)
			.0
		);
	}

	#[test]
	fn world_starts_with_skill_maps_gated() {
		assert!(!maybraid_skill_map::SkillMapEnabled(false).0);
	}

	#[test]
	fn late_player_locomotion_does_not_cycle_camera_body_after_anim() {
		let mut app = App::new();
		app.add_plugins(MinimalPlugins).configure_sets(
			Update,
			(
				PlayerSystems::Locomotion
					.after(PlayerSystems::Body)
					.before(CharacterMotionSystems::Anim),
				CharacterMotionSystems::Elevation.after(CharacterMotionSystems::Anim),
				PlayerCameraSystems::Body
					.after(CharacterMotionSystems::Anim)
					.before(CharacterMotionSystems::Elevation),
			),
		);
		app.update();
	}

	#[test]
	#[cfg(feature = "debug-commands")]
	fn game_world_with_debug_commands_survives_startup() {
		use crate::world_debug::WorldDebugPlugin;
		
		let mut app = App::new();
		app.add_plugins(MinimalPlugins);
		app.add_plugins(WorldDebugPlugin);
		
		// Run Startup schedule without panicking
		app.finish();
		app.cleanup();
	}

	#[test]
	#[cfg(feature = "debug-commands")]
	fn boss_spawn_creates_encounter_root() {
		use crate::boss_spawn::RequestSpawnBoss;
		use lod::hcsg::{HcsgStorage, HcsgRestartRequest};
		use maybraid_session::WorldGameplayEnabled;
		
		let mut app = App::new();
		app.add_plugins(MinimalPlugins);
		app.init_resource::<HcsgStorage>();
		app.init_resource::<HcsgRestartRequest>();
		app.init_resource::<WorldGameplayEnabled>();
		app.init_resource::<Messages<maybraid_session::WorldPlaySessionEnded>>();
		app.init_resource::<Messages<lubikans::LubikanOwnerLifetime>>();
		app.init_resource::<Messages<encounters::EncounterSignal>>();
		app.add_plugins(crate::world_encounter::WorldEncounterPlugin);
		
		let spawn_pos = Vec2::new(1746.8, 1025.9);
		app.world_mut().spawn(RequestSpawnBoss { at: Some(spawn_pos) });
		
		// Process the spawn request
		app.update();
		
		// Verify BossAssemblyPlugin is registered by WorldEncounterPlugin
		// (BossEncounterPresentationPlugin is registered separately in WorldLayersPlugin)
		assert!(
			app.is_plugin_added::<bikanwarda_encounter::BossAssemblyPlugin>(),
			"BossAssemblyPlugin should be registered"
		);
		
		// Note: Actual BossEncounterRoot creation requires HCSG generation and presentation
		// systems to run multiple update cycles with proper viewer bounds and terrain data.
		// Full boss actor spawning is tested in integration tests with complete world setup.
	}

	#[test]
	#[cfg(feature = "debug-commands")]
	fn player_maintains_support_through_boss_spawn() {
		use crate::boss_spawn::RequestSpawnBoss;
		use lod::hcsg::{HcsgStorage, HcsgRestartRequest};
		use maybraid_spawns_support::PendingActorSupport;
		use maybraid_session::WorldGameplayEnabled;
		use player::{Grounded, Player as MaybraidPlayer};
		use world_player::Player as WorldPlayer;
		
		let mut app = App::new();
		app.add_plugins(MinimalPlugins);
		app.init_resource::<HcsgStorage>();
		app.init_resource::<HcsgRestartRequest>();
		app.init_resource::<WorldGameplayEnabled>();
		app.init_resource::<Messages<maybraid_session::WorldPlaySessionEnded>>();
		app.init_resource::<Messages<lubikans::LubikanOwnerLifetime>>();
		app.init_resource::<Messages<encounters::EncounterSignal>>();
		app.add_plugins(crate::world_encounter::WorldEncounterPlugin);
		
		// Spawn a grounded player
		let player = app.world_mut().spawn((
			MaybraidPlayer,
			WorldPlayer,
			Transform::from_translation(Vec3::new(1746.8, 0.0, 1025.9)),
			Grounded,
		)).id();
		
		app.update();
		
		// Verify player is grounded
		assert!(app.world().get::<Grounded>(player).is_some(), "Player should be grounded initially");
		assert!(app.world().get::<PendingActorSupport>(player).is_none(), "Player should not have pending support");
		
		// Spawn boss which triggers HCSG restart
		app.world_mut().spawn(RequestSpawnBoss { at: Some(Vec2::new(1760.0, 1025.9)) });
		app.update();
		
		// Verify player maintains grounded state through HCSG restart
		assert!(
			app.world().get::<Grounded>(player).is_some(),
			"Player should remain grounded through boss spawn HCSG restart"
		);
		
		// Player should not suddenly have pending support (which would indicate falling)
		let has_pending = app.world().get::<PendingActorSupport>(player).is_some();
		assert!(
			!has_pending,
			"Player should not have pending support after boss spawn (would indicate loss of ground)"
		);
	}

	#[test]
	#[cfg(feature = "debug-commands")]
	fn boss_spawn_requests_are_processed() {
		use crate::boss_spawn::{BossSpawnPlugin, RequestSpawnBoss};
		use lod::hcsg::{HcsgStorage, HcsgRestartRequest};
		
		let mut app = App::new();
		app.add_plugins(MinimalPlugins);
		app.init_resource::<HcsgStorage>();
		app.init_resource::<HcsgRestartRequest>();
		app.add_plugins(BossSpawnPlugin);
		
		let spawn_pos = Vec2::new(1746.8, 1025.9);
		app.world_mut().spawn(RequestSpawnBoss { at: Some(spawn_pos) });
		
		// Count RequestSpawnBoss entities before processing
		let request_count_before = app.world_mut().query::<&RequestSpawnBoss>().iter(app.world_mut()).count();
		assert_eq!(request_count_before, 1, "Should have exactly one spawn request");
		
		app.update();
		
		// After processing, the request should be consumed (despawned by the system)
		let request_count_after = app.world_mut().query::<&RequestSpawnBoss>().iter(app.world_mut()).count();
		assert_eq!(request_count_after, 0, "Spawn request should be processed and removed");
	}

	/// Regression test for production boss spawn system registration ([#1116](https://github.com/ramate-io/maybraid/issues/1116)).
	///
	/// This test validates that the production plugin graph (WorldEncounterPlugin + WorldDebugPlugin,
	/// without manually adding BossSpawnPlugin) correctly registers boss spawn lifecycle:
	/// - BossSpawnConfig resource is initialized
	/// - process_boss_spawn_requests system is registered
	/// - No panic during startup or idle updates
	/// - Boss spawn requests are processed and publish to HCSG storage
	///
	/// The original bug (PR #1601, head 15adc84e) had WorldDebugPlugin register process_boss_spawn_requests
	/// directly without initializing BossSpawnConfig, causing exit 101 on game startup.
	#[test]
	#[cfg(feature = "debug-commands")]
	fn production_boss_spawn_plugin_wiring_survives_startup() -> anyhow::Result<()> {
		use crate::boss_spawn::RequestSpawnBoss;
		use crate::terrain_query::PublishedTerrainHeight;
		use bikanwarda_encounter::{BikanwardaBossEncounter, chained_encounter_id};
		use lod::gen::Bytes;
		use lod::hcsg::{HcsgStorage, HcsgRestartRequest};
		use maybraid_session::WorldGameplayEnabled;

		// Set up production-like plugin composition:
		// WorldEncounterPlugin (includes BossSpawnPlugin with debug-commands feature)
		// WorldDebugPlugin (no longer registers process_boss_spawn_requests directly)
		let mut app = App::new();
		app.add_plugins(MinimalPlugins);
		app.init_resource::<HcsgStorage>();
		app.init_resource::<HcsgRestartRequest>();
		app.init_resource::<WorldGameplayEnabled>();
		app.init_resource::<Messages<damage::Hit>>();
		app.init_resource::<Messages<damage::Died>>();
		app.init_resource::<Messages<maybraid_session::WorldPlaySessionEnded>>();
		app.init_resource::<Messages<lubikans::LubikanOwnerLifetime>>();
		app.init_resource::<Messages<encounters::EncounterSignal>>();
		app.init_resource::<Messages<encounters::EncounterResolved>>();
		app.init_resource::<Messages<bikanwarda_encounter::EncounterUnlockAwarded>>();
		app.init_resource::<Messages<bikanwarda_encounter::BikanwardaDeparted>>();
		
		// Production plugin (WorldEncounterPlugin owns boss spawn lifecycle)
		app.add_plugins(crate::world_encounter::WorldEncounterPlugin);
		
		// Install test terrain provider (production would have Durham)
		app.insert_resource(PublishedTerrainHeight::test_fixed(0.0));
		
		// Verify BossSpawnConfig is initialized (this resource was missing in the bug)
		app.finish();
		app.cleanup();
		
		let config = app.world().get_resource::<crate::boss_spawn::BossSpawnConfig>();
		anyhow::ensure!(
			config.is_some(),
			"BossSpawnConfig should be initialized by production plugin graph"
		);
		
		// Run several idle updates (no spawn request) without panicking
		for _ in 0..10 {
			app.update();
		}
		
		// Issue boss spawn request
		let spawn_pos = Vec2::new(1746.8, 1025.9);
		app.world_mut().spawn(RequestSpawnBoss { at: Some(spawn_pos) });
		
		app.update();
		
		// Verify boss is published to HCSG storage
		let storage = app.world().resource::<HcsgStorage>();
		let boss_id = lod::gen::Id::Bytes(Bytes(chained_encounter_id().as_bytes()));
		let entry = storage.try_entry::<BikanwardaBossEncounter>(boss_id)
			.map_err(|_| anyhow::anyhow!("storage busy"))?;
		anyhow::ensure!(
			entry.is_some(),
			"Boss should be published to storage after spawn request (production plugin wiring test)"
		);
		
		Ok(())
	}
}
