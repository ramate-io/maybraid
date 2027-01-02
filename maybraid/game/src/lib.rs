//! Maybraid game executable: home shell over the world playground.

mod agent_observe;
mod flow;
mod load;
mod panic_log;
mod paths;
#[cfg(test)]
mod pause_input_tests;
mod recovery;
mod shell;
mod supervisor;

pub use flow::{GameFlow, HomeRoute, PauseMenuRoute, PlaySession, WorldPause};
pub use panic_log::{
	ENV_LOGS, append_error_log, error_log_path, install_panic_log_hook, log_dir, panic_log_path,
};
pub use paths::assets_root;
pub use recovery::{
	ENV_STRICT_ERRORS, LastRecovery, RecoverBoot, RecoveryDestination, RecoveryMode,
	RecoveryPlugin, RecoverySystems, RecoveryToast, can_resume_world, clear_recovery_inbox,
	recovery_destination, strict_errors_from_env, take_recovery_requests,
};
pub use supervisor::{
	ENV_SUPERVISE, ENV_SUPERVISED, RELAUNCH_MAX, RELAUNCH_WINDOW, already_supervised, can_relaunch,
	child_command_args, child_is_abnormal, maybe_supervise, should_run_supervisor,
};

use crate::recovery::remember_world_session;
use crate::shell::{
	ShellRoute, apply_pause_character_look, apply_shell_look, attach_preview_camera,
	despawn_loading_backdrop, detach_preview_camera, enter_characters, enter_home,
	enter_loading_world, enter_world, enter_world_menu, exit_world_menu,
	resolve_session_capabilities, restore_stashed_world_camera, spawn_loading_backdrop,
	stamp_preview_render_layers,
};
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::window::PrimaryWindow;
use lubikans::{LubikanBodyOf, LubikanLedger, LubikanOrder};
use maybraid_character_controller::{ActorIntentEvent, CharacterIntent};
use maybraid_controllers_core::{InputRouter, InputRouting, InputSource};
use maybraid_gameplay::GameplayPlugin;
use maybraid_menu_controller::{MenuController, MenuControllerPlugin, MenuStartPolicy};
use maybraid_session::{
	SessionCapabilities, SessionCapabilitySystems, WorldGameplayEnabled, WorldPlaySessionEnded,
};
use maybraid_sky::ShadowQuality;

use maybraid_virtual_pad_controller::PrimaryVirtualPad;
use maybraid_world::{
	AdapterKind, AgentDrive, DEVICE_TIER_ENV, Durham, InventoryEditCameraFollow,
	PlayerArrivalIntent, PlayerPhysicsEnabled, PlayerSpawnXz, QuestWaypointOwner, QuestWaypointSystems,
	TerrainStreaming, VISUAL_STYLE_ENV, VisualStyle,
	VisualStyleSetting, VisualStyleSignals, WorldMenuShell, WorldPlayerLoadout, WorldPlugin,
	WorldSceneryVisible, WorldSurfaceReady, WorldSurfaceSet, WorldWaypoints, host_memory_bytes,
	parse_device_tier_env, parse_visual_style_env, reset_first_spawn_offer,
	resume_discovery_from_saved_waypoints,
};
use menu_components::{MENU_CLEAR, MenuBackRequested, TextMenuSystems};
use menu_playground::{
	ActiveCharacter, CharacterEditBaseline, CharacterEditorReturn, CharacterMenuState,
	CharacterPreviewPlugin, CharacterScreenPlugin, CharacterSessionPlugin, EditingCharacter,
	RequestEditCharacter,
};
use menu_screens::{
	CreateCharacterPlugin, GalleryScreen, GameMode, HomeMenuChoice, HomeScreenPlugin,
	InGameMenuChoice, InGameScreen, InGameScreenPlugin, InGameSettings, InGameSettingsScreen,
	InGameSettingsSystems, InGameShadowQuality, InGameVisualStyle, LoadingScreenPlugin,
	LoadingScreenSystems, MenuScreen, MenuScreens, RenderScaleReadout, SpinRevealScreen,
	VisualStyleProvenance, cancel_pending_create, request_show_gallery, request_show_home,
	request_show_in_game, request_show_in_game_settings,
};

pub struct GamePlugin;

impl Plugin for GamePlugin {
	fn build(&self, app: &mut App) {
		app.add_plugins(WorldPlugin::game())
			.add_plugins(GameplayPlugin)
			.init_resource::<QuestWaypointOwner>()
			.add_systems(PreUpdate, sync_quest_waypoint_owner.before(QuestWaypointSystems::Load))
			.configure_sets(
				Update,
				QuestWaypointSystems::Track.after(InGameSettingsSystems::ApplyChoice),
			)
			.insert_resource(WorldGameplayEnabled(false))
			.insert_resource(SessionCapabilities::default())
			.insert_resource(WorldMenuShell(true))
			.insert_resource(InventoryEditCameraFollow(false))
			.insert_resource(PlayerPhysicsEnabled(false))
			.insert_resource(TerrainStreaming::<Durham>::new(false))
			.insert_resource(WorldSceneryVisible(false))
			.insert_resource(ClearColor(MENU_CLEAR))
			.init_resource::<PlaySession>()
			.init_state::<GameFlow>()
			.add_sub_state::<WorldPause>();
		if !app.world().contains_resource::<RecoveryMode>() {
			app.insert_resource(RecoveryMode::from_runtime(false));
		}
		let recovery_mode = *app.world().resource::<RecoveryMode>();
		app.add_plugins(RecoveryPlugin { mode: recovery_mode })
			.add_plugins((
				maybraid_game_mode_reliquary::ReliquaryPlugin,
				HomeScreenPlugin,
				InGameScreenPlugin,
				LoadingScreenPlugin,
				CreateCharacterPlugin,
				CharacterSessionPlugin,
				CharacterScreenPlugin,
				CharacterPreviewPlugin,
				MenuControllerPlugin,
			))
			.add_systems(
				OnEnter(GameFlow::Home),
				(enter_home, clear_play_session, apply_shell_look, attach_preview_camera).chain(),
			)
			.add_systems(
				OnEnter(GameFlow::Characters),
				(enter_characters, apply_shell_look, attach_preview_camera),
			)
			.add_systems(OnExit(GameFlow::Characters), detach_preview_camera)
			.add_systems(
				OnEnter(GameFlow::LoadingWorld),
				(
					enter_loading_world,
					spawn_loading_backdrop,
					reset_surface_ready,
					apply_shell_look,
					detach_preview_camera,
					crate::load::arm_first_load,
					load_active_player_loadout,
					remember_world_session,
					reset_first_spawn_offer,
					resume_discovery_from_saved_waypoints,
				)
					.chain(),
			)
			.add_systems(
				OnExit(GameFlow::LoadingWorld),
				(despawn_loading_backdrop, crate::load::disarm_first_load),
			)
			.add_systems(
				OnEnter(GameFlow::World),
				(load_active_player_loadout, enter_world, apply_shell_look, detach_preview_camera)
					.chain(),
			)
			.add_systems(OnEnter(WorldPause::Playing), apply_shell_look)
			// Damage retires the player in PostUpdate, after Start can suspend
			// their source. Resolve both requests before state transitions run.
			.add_systems(
				Last,
				yield_pause_to_respawn
					.run_if(in_state(GameFlow::World))
					.run_if(maybraid_world::death_picker_pending),
			)
			.add_systems(OnEnter(WorldPause::Menu), (enter_world_menu, apply_shell_look))
			.add_systems(OnExit(WorldPause::Menu), (exit_world_menu, restore_stashed_world_camera))
			.add_systems(
				PostStartup,
				(
					(
						boot_shell,
						apply_shell_look,
						attach_preview_camera.run_if(not(starting_discovery_at_override)),
					)
						.chain(),
					sync_world_shadows,
					(
						apply_unsaved_visual_style_from_host,
						sync_world_render_scale,
						sync_render_scale_readout,
					)
						.chain(),
				),
			)
			.add_systems(Update, shell::sync_scenery_and_editor.in_set(SessionCapabilitySystems));
		if app.world().contains_resource::<AgentDrive>() {
			app.init_resource::<crate::agent_observe::AgentShowRequestMemory>().add_systems(
				Update,
				(
					crate::agent_observe::publish_agent_menu_shell,
					crate::agent_observe::publish_agent_menu_focus,
				)
					.chain(),
			);
		}
		app.add_observer(shell_menu_back)
			.add_observer(toggle_world_pause)
			.add_systems(
				Update,
				configure_pause_menu.before(maybraid_controllers_core::CaptureResolveSystems),
			)
			.add_systems(
				Update,
				(
					stamp_preview_render_layers,
					crate::load::finish_world_loading
						.run_if(in_state(GameFlow::LoadingWorld))
						.after(WorldSurfaceSet)
						.before(LoadingScreenSystems::Apply),
					route_home_choice.run_if(in_state(GameFlow::Home)),
					route_in_game_choice.run_if(in_state(WorldPause::Menu)),
					apply_pause_character_look.run_if(in_state(WorldPause::Menu)),
					// Discard restores the baseline from a Navigate observer; write it
					// to the live player before the swap drops the editor return.
					sync_world_loadout_from_editor
						.after(TextMenuSystems::Navigate)
						.run_if(in_state(WorldPause::Menu)),
					persist_changed_player_inventory,
					sync_world_waypoints.after(InGameSettingsSystems::ApplyChoice),
					sync_world_shadows,
					(
						apply_unsaved_visual_style_from_host,
						sync_world_render_scale,
						sync_render_scale_readout,
					)
						.chain()
						.after(InGameSettingsSystems::ApplyChoice)
						.before(InGameSettingsSystems::Show),
					resolve_session_capabilities.in_set(SessionCapabilitySystems),
				),
			);
	}
}

fn starting_discovery_at_override(spawn: Res<PlayerSpawnXz>) -> bool {
	spawn.0.is_some()
}

fn boot_shell(
	spawn: Res<PlayerSpawnXz>,
	recover: Option<Res<crate::recovery::RecoverBoot>>,
	active: Option<Res<ActiveCharacter>>,
	save_root: Res<character_persist::SaveRoot>,
	mut route: ShellRoute,
	mut mode: ResMut<GameMode>,
	mut commands: Commands,
	screens: MenuScreens,
) {
	if spawn.0.is_some() {
		mode.label = String::from("Discovery");
		commands.insert_resource(PlaySession::Discovery);
		enter_loading_world(commands, screens);
		route.enter(GameFlow::LoadingWorld);
		return;
	}
	if recover.is_some() && crate::recovery::can_resume_world(save_root.as_ref(), active.is_some())
	{
		mode.label = String::from("Discovery");
		commands.insert_resource(PlaySession::Discovery);
		commands.insert_resource(PlayerArrivalIntent::ResumeSaved);
		commands.insert_resource(crate::recovery::RecoveryToast::restarted_to_world());
		enter_loading_world(commands, screens);
		route.enter(GameFlow::LoadingWorld);
		return;
	}
	if recover.is_some() {
		commands.insert_resource(crate::recovery::RecoveryToast::restarted_to_home());
	}
	enter_home(commands);
}

fn reset_surface_ready(mut ready: ResMut<WorldSurfaceReady>) {
	ready.0 = false;
}

/// Leave / Home: drop the session.
fn clear_play_session(
	mut session: ResMut<PlaySession>,
	save_root: Option<Res<character_persist::SaveRoot>>,
	mut mode: ResMut<GameMode>,
	mut ready: ResMut<WorldSurfaceReady>,
	mut capabilities: ResMut<SessionCapabilities>,
	mut router: InputRouting,
	mut ended: MessageWriter<WorldPlaySessionEnded>,
) {
	if *session == PlaySession::Discovery {
		if let Some(save_root) = save_root {
			crate::recovery::clear_last_session(&save_root);
		}
	}
	ready.0 = false;
	*session = PlaySession::None;
	mode.label = String::from(PlaySession::Discovery.label());
	capabilities.uninstall_play();
	router.set_paused(false);
	ended.write(WorldPlaySessionEnded);
}

fn load_active_player_loadout(
	mut commands: Commands,
	active: Option<Res<ActiveCharacter>>,
	save_root: Res<character_persist::SaveRoot>,
) {
	commands.remove_resource::<WorldPlayerLoadout>();
	let Some(active) = active else {
		warn!("entering world without an active character; using the default world loadout");
		return;
	};
	let loadout = match read_player_loadout(save_root.as_ref(), active.id) {
		Ok(loadout) => loadout,
		Err(error) => {
			warn!("failed to load active player {} for world: {error}", active.id.to_hex());
			return;
		}
	};
	commands.insert_resource(loadout);
}

fn read_player_loadout(
	save_root: &character_persist::SaveRoot,
	id: character_persist::CharacterId,
) -> Result<WorldPlayerLoadout, character_persist::PersistError> {
	let model = character_model_user::load(save_root, id)?;
	let inventory = character_inventory_user::load(save_root, id)?;
	Ok(WorldPlayerLoadout::new(id.to_hex(), model.appearance, inventory).with_name(model.name))
}

fn route_home_choice(
	mut choices: MessageReader<HomeMenuChoice>,
	mut route: ShellRoute,
	mut mode: ResMut<GameMode>,
	mut commands: Commands,
) {
	let Some(choice) = choices.read().last().copied() else {
		return;
	};
	match HomeRoute::from_choice(choice) {
		HomeRoute::World { session } => {
			commands.insert_resource(session);
			commands.insert_resource(PlayerArrivalIntent::Choose);
			mode.label = String::from(session.label());
			route.enter(GameFlow::LoadingWorld);
		}
		HomeRoute::Characters => route.enter(GameFlow::Characters),
		HomeRoute::Settings => request_show_in_game_settings(&mut commands),
		HomeRoute::Unimplemented => {}
	}
}

fn route_in_game_choice(
	mut choices: MessageReader<InGameMenuChoice>,
	mut route: ShellRoute,
	mut commands: Commands,
	mut edits: MessageWriter<RequestEditCharacter>,
	active: Option<Res<ActiveCharacter>>,
	loadout: Option<Res<WorldPlayerLoadout>>,
	router: Option<Res<InputRouter>>,
	ledgers: Query<&LubikanLedger>,
	bodies: Query<&LubikanBodyOf>,
) {
	let Some(choice) = choices.read().last().copied() else {
		return;
	};
	match PauseMenuRoute::from_choice(choice) {
		PauseMenuRoute::Leave => route.enter(GameFlow::Home),
		PauseMenuRoute::Settings => request_show_in_game_settings(&mut commands),
		PauseMenuRoute::Character => {
			let Some(active) = active else {
				warn!("pause character: no active character");
				return;
			};
			if !plays_saved_character(loadout.as_deref(), active.as_ref()) {
				warn!("pause character: the world loadout is not the active character's");
				return;
			}
			edits.write(RequestEditCharacter {
				id: active.id,
				return_to: CharacterEditorReturn::InGame,
				inventory: loadout.map(|loadout| loadout.inventory.clone()),
				lubikans: router
					.as_ref()
					.and_then(|router| router.actor(InputSource::local_pad()))
					.and_then(|actor| {
						let body = actor.entity();
						let holder = bodies.get(body).map(LubikanBodyOf::character).unwrap_or(body);
						ledgers.get(holder).ok()
					})
					.map(LubikanOrder::from_ledger),
			});
		}
		PauseMenuRoute::Stay => {}
	}
}

fn persist_changed_player_inventory(
	loadout: Option<Res<WorldPlayerLoadout>>,
	active: Option<Res<ActiveCharacter>>,
	save_root: Res<character_persist::SaveRoot>,
) {
	let Some(loadout) = loadout else {
		return;
	};
	if !loadout.is_changed() {
		return;
	}
	let Some(active) = active else {
		return;
	};
	if !plays_saved_character(Some(&loadout), &active) {
		return;
	}
	if let Err(error) = character_inventory_user::save(&save_root, active.id, &loadout.inventory) {
		warn!("failed to persist inventory {}: {error}", active.id.to_hex());
	}
}

/// A world loadout under another key must not reach the active character's files,
/// neither through its bag nor through the editor.
fn plays_saved_character(loadout: Option<&WorldPlayerLoadout>, active: &ActiveCharacter) -> bool {
	loadout.is_none_or(|loadout| loadout.key == active.id.to_hex())
}

fn sync_world_loadout_from_editor(
	baseline: Option<Res<CharacterEditBaseline>>,
	editing: Option<Res<EditingCharacter>>,
	menu: Res<CharacterMenuState>,
	return_to: Option<Res<CharacterEditorReturn>>,
	mut commands: Commands,
	router: Option<Res<InputRouter>>,
	mut ledgers: Query<&mut LubikanLedger>,
	bodies: Query<&LubikanBodyOf>,
) {
	if return_to.is_none_or(|return_to| !return_to.uses_live_world_player()) {
		return;
	}
	let Some(editing) = editing else {
		return;
	};
	if !menu.is_changed() && baseline.as_ref().is_none_or(|baseline| !baseline.is_changed()) {
		return;
	}
	if let Some(actor) = router.as_ref().and_then(|router| router.actor(InputSource::local_pad())) {
		let body = actor.entity();
		let holder = bodies.get(body).map(LubikanBodyOf::character).unwrap_or(body);
		if let Ok(mut ledger) = ledgers.get_mut(holder) {
			ledger.apply_order(&menu.0.lubikans);
		}
	}
	commands.insert_resource(
		WorldPlayerLoadout::new(
			editing.id.to_hex(),
			menu.0.appearance(),
			menu.0.inventory.clone().unwrap_or_default(),
		)
		.with_name(menu.0.saved_name()),
	);
}

fn sync_world_waypoints(settings: Res<InGameSettings>, mut waypoints: ResMut<WorldWaypoints>) {
	waypoints.set_if_neq(WorldWaypoints { mobs: settings.waypoints.mobs });
}

fn sync_quest_waypoint_owner(
	active: Option<Res<ActiveCharacter>>,
	mut owner: ResMut<QuestWaypointOwner>,
) {
	let active = active.as_ref().map(|active| active.id);
	if owner.0 != active {
		owner.0 = active;
	}
}

fn sync_world_shadows(settings: Res<InGameSettings>, mut quality: ResMut<ShadowQuality>) {
	let wanted = match settings.shadows {
		InGameShadowQuality::High => ShadowQuality::High,
		InGameShadowQuality::Low => ShadowQuality::Low,
		InGameShadowQuality::Off => ShadowQuality::Off,
	};
	if *quality != wanted {
		*quality = wanted;
	}
}

fn apply_unsaved_visual_style_from_host(
	mut provenance: ResMut<VisualStyleProvenance>,
	mut settings: ResMut<InGameSettings>,
	adapter: Option<Res<RenderAdapterInfo>>,
	windows: Query<&Window, With<PrimaryWindow>>,
) {
	if !provenance.is_pending() {
		return;
	}
	let Some(adapter) = adapter else {
		return;
	};
	let window = match windows.single() {
		Ok(window) => UVec2::new(window.physical_width(), window.physical_height()),
		Err(_) => UVec2::ZERO,
	};
	let signals = VisualStyleSignals {
		adapter_kind: AdapterKind::from_wgpu_device_type_name(&format!(
			"{:?}",
			adapter.device_type
		)),
		name: adapter.name.clone(),
		driver: adapter.driver.clone(),
		driver_info: adapter.driver_info.clone(),
		window,
		cpu_cores: std::thread::available_parallelism().ok().map(|n| n.get() as u32),
		memory_bytes: host_memory_bytes(),
		device_tier: parse_device_tier_env(std::env::var(DEVICE_TIER_ENV).ok().as_deref()),
	};
	let Some(pick) = provenance.apply_unsaved_default(&mut settings, &signals) else {
		return;
	};
	info!("visual style default {:?} ({})", pick.style, pick.reason.as_str());
}

fn sync_world_render_scale(
	settings: Res<InGameSettings>,
	mut visual_style: ResMut<VisualStyleSetting>,
) {
	let env = parse_visual_style_env(std::env::var(VISUAL_STYLE_ENV).ok().as_deref());
	if env.is_some() || settings.is_changed() || visual_style.requested().is_none() {
		apply_settings_to_visual_style(&mut visual_style, settings.visual_style, env);
	}
}

fn apply_settings_to_visual_style(
	style: &mut VisualStyleSetting,
	preference: InGameVisualStyle,
	env: Option<VisualStyle>,
) {
	let wanted = env.unwrap_or_else(|| preference.to_visual_style());
	if style.requested() == Some(wanted) {
		return;
	}
	style.set(wanted);
}

fn sync_render_scale_readout(
	style: Res<VisualStyleSetting>,
	windows: Query<&Window, With<PrimaryWindow>>,
	provenance: Res<VisualStyleProvenance>,
	mut readout: ResMut<RenderScaleReadout>,
) {
	let env = parse_visual_style_env(std::env::var(VISUAL_STYLE_ENV).ok().as_deref());
	let (physical, factor) = match windows.single() {
		Ok(window) => {
			(UVec2::new(window.physical_width(), window.physical_height()), window.scale_factor())
		}
		Err(_) => (UVec2::ZERO, 1.0),
	};
	let next = visual_style_readout(&style, physical, factor, env, *provenance);
	if *readout != next {
		*readout = next;
	}
}

fn visual_style_readout(
	style: &VisualStyleSetting,
	window_physical: UVec2,
	window_scale_factor: f32,
	env_override: Option<VisualStyle>,
	provenance: VisualStyleProvenance,
) -> RenderScaleReadout {
	let plan = style.plan(window_physical, window_scale_factor);
	let effective_scale = if window_physical.y == 0 {
		1.0
	} else {
		plan.target_size.y as f32 / window_physical.y as f32
	};
	RenderScaleReadout {
		style: plan.style,
		effective_scale,
		window_physical,
		target_physical: plan.target_size,
		env_override,
		auto_reason: provenance.auto_reason(),
	}
}

/// The application has one host shell. A secondary UI session cannot navigate it.
fn shell_menu_back(
	mut event: On<MenuBackRequested>,
	mut commands: Commands,
	primary: Option<Res<PrimaryVirtualPad>>,
	parents: Query<&ChildOf>,
	screens: Query<
		(
			Option<&InGameSettingsScreen>,
			Option<&SpinRevealScreen>,
			Option<&GalleryScreen>,
			Option<&MenuController>,
		),
		With<MenuScreen>,
	>,
) {
	if event.source.is_some() && event.source != primary.as_ref().map(|pad| pad.0) {
		return;
	}
	let root = std::iter::once(event.entity)
		.chain(parents.iter_ancestors(event.entity))
		.find_map(|entity| screens.get(entity).ok().map(|screen| (entity, screen)));
	let Some((root, (settings, spin, gallery, controller))) = root else {
		return;
	};
	if controller
		.and_then(|controller| controller.source)
		.is_some_and(|source| source.entity() != primary.as_ref().map(|pad| pad.0))
	{
		return;
	}
	let (settings, spin, gallery) = (settings.copied(), spin.is_some(), gallery.is_some());
	event.propagate(false);
	event.queue(&mut commands, move |world| {
		if !world.entities().contains(root) {
			return;
		}
		if settings.is_some_and(|screen| screen.request_parent(&mut world.commands())) {
			return;
		}
		let flow = world.get_resource::<State<GameFlow>>().map(|flow| *flow.get());
		match flow {
			Some(GameFlow::Home) if settings.is_some() => request_show_home(&mut world.commands()),
			Some(GameFlow::World)
				if settings.is_some()
					&& world
						.get_resource::<State<WorldPause>>()
						.is_some_and(|pause| *pause.get() == WorldPause::Menu) =>
			{
				request_show_in_game(&mut world.commands())
			}
			Some(GameFlow::Characters) if spin => {
				let mut commands = world.commands();
				cancel_pending_create(&mut commands);
				request_show_gallery(&mut commands);
			}
			Some(GameFlow::Characters) if gallery => {
				if let Some(mut flow) = world.get_resource_mut::<NextState<GameFlow>>() {
					flow.set(GameFlow::Home);
				}
			}
			_ => {}
		}
	});
}

fn configure_pause_menu(
	primary: Option<Res<PrimaryVirtualPad>>,
	mut menus: Query<&mut MenuController, With<InGameScreen>>,
) {
	for mut controller in &mut menus {
		if controller.source.is_none()
			|| controller.source.and_then(|source| source.entity())
				== primary.as_ref().map(|pad| pad.0)
		{
			controller.start = MenuStartPolicy::Shell;
		}
	}
}

fn yield_pause_to_respawn(
	pause: Option<Res<State<WorldPause>>>,
	mut next: ResMut<NextState<WorldPause>>,
	primary: Option<Res<PrimaryVirtualPad>>,
	mut routing: InputRouting,
) {
	let Some(current) = pause else {
		return;
	};
	if *current.get() == WorldPause::Menu {
		// Use the normal exit hooks to release menu captures and camera state.
		next.set(WorldPause::Playing);
	} else if matches!(*next, NextState::Pending(WorldPause::Menu)) {
		*next = NextState::Unchanged;
	}
	let source = primary.map_or(InputSource::local_pad(), |pad| InputSource::virtual_pad(pad.0));
	if routing.has_suspension(source, maybraid_controllers_core::ScopeOwner::pause()) {
		routing.set_source_paused(source, false);
	}
}

/// Where Start sends the pause state, if anywhere. Play opens pause and the
/// pause root closes it; on a pause sub-screen (character editor, settings)
/// Start is that screen's Select.
fn start_pause_target(pause: WorldPause, sub_screen: bool) -> Option<WorldPause> {
	match pause {
		WorldPause::Playing => Some(WorldPause::Menu),
		WorldPause::Menu if sub_screen => None,
		WorldPause::Menu => Some(WorldPause::Playing),
	}
}

/// Pause consumes only the addressed primary host's shell intent. The menu
/// controller decides whether Start belongs to a submenu before this delivery.
fn toggle_world_pause(
	event: On<ActorIntentEvent>,
	primary: Option<Res<PrimaryVirtualPad>>,
	flow: Option<Res<State<GameFlow>>>,
	pause: Option<Res<State<WorldPause>>>,
	next: Option<ResMut<NextState<WorldPause>>>,
	sub_screens: Query<(), (With<MenuScreen>, Without<InGameScreen>)>,
	mut routing: InputRouting,
) {
	if !matches!(event.input.payload(), CharacterIntent::InGameMenu)
		|| event.input.source().entity() != primary.as_ref().map(|pad| pad.0)
		|| primary.is_none()
		|| !flow.is_some_and(|flow| *flow.get() == GameFlow::World)
	{
		return;
	}
	let (Some(pause), Some(mut next)) = (pause, next) else {
		return;
	};
	if let Some(target) = start_pause_target(*pause.get(), !sub_screens.is_empty()) {
		// Retire pending gameplay commands immediately, before any later input
		// from this same physical frame can start firing or cooking a grenade.
		routing.set_source_paused(event.input.source(), target == WorldPause::Menu);
		next.set(target);
	}
}

#[cfg(test)]
mod tests {
	use bevy::ecs::system::RunSystemOnce;
	use bevy::prelude::*;
	use character_items::{
		ClothingMaterial, ClothingMesh, FirearmMesh, Inventory, InventoryItem, ItemColor,
	};
	use character_model_user::CharacterModel;
	use character_persist::{CharacterId, SaveRoot};
	use characters::CharacterAppearance;
	use menu_playground::ActiveCharacter;

	use crate::{
		GameFlow, PlaySession, apply_settings_to_visual_style, assets_root, clear_play_session,
		load_active_player_loadout, persist_changed_player_inventory, read_player_loadout,
		route_home_choice, sync_world_loadout_from_editor,
		sync_world_shadows, visual_style_readout,
	};
	use maybraid_controllers_core::{InputRouter, RoutingEvent};
	use maybraid_session::{SessionCapabilities, WorldPlaySessionEnded};
	use maybraid_sky::ShadowQuality;

	use maybraid_world::{VisualStyle, VisualStyleSetting, WorldPlayerLoadout, WorldSurfaceReady};
	use menu_playground::{
		CharacterEditBaseline, CharacterEditorReturn, CharacterMenuState, EditingCharacter,
	};
	use menu_screens::{
		GameMode, HomeMenuChoice, InGameSettings, InGameShadowQuality, InGameVisualStyle,
		RenderScaleReadout, VisualStyleProvenance,
	};

	#[test]
	fn crate_assets_contain_barlow() {
		let font = assets_root().join("fonts/barlow/BarlowSemiCondensed-Regular.ttf");
		assert!(font.is_file(), "expected Barlow at {}", font.display());
	}

	#[test]
	fn recover_boot_resumes_discovery_when_the_session_is_valid() -> anyhow::Result<()> {
		let dir = tempfile::tempdir()?;
		let root = SaveRoot::at(dir.path());
		crate::recovery::write_last_session(&root, PlaySession::Discovery);
		let mut world = World::new();
		world.insert_resource(root);
		world.insert_resource(crate::recovery::RecoverBoot);
		world.insert_resource(ActiveCharacter { id: CharacterId(1) });
		world.insert_resource(maybraid_world::PlayerSpawnXz(None));
		world.insert_resource(NextState::<GameFlow>::Unchanged);
		world.insert_resource(NextState::<layer_stack::ActiveGenerationMode>::Unchanged);
		world.insert_resource(GameMode::default());
		world.insert_resource(PlaySession::None);
		world
			.run_system_once(crate::boot_shell)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(matches!(
			world.resource::<NextState<GameFlow>>(),
			NextState::Pending(GameFlow::LoadingWorld)
		));
		assert_eq!(*world.resource::<PlaySession>(), PlaySession::Discovery);
		assert_eq!(
			*world.resource::<crate::PlayerArrivalIntent>(),
			crate::PlayerArrivalIntent::ResumeSaved
		);
		anyhow::ensure!(world.get_resource::<crate::recovery::RecoveryToast>().is_some());
		Ok(())
	}

	#[test]
	fn recover_boot_stays_home_without_a_last_session() -> anyhow::Result<()> {
		let dir = tempfile::tempdir()?;
		let mut world = World::new();
		world.insert_resource(SaveRoot::at(dir.path()));
		world.insert_resource(crate::recovery::RecoverBoot);
		world.insert_resource(maybraid_world::PlayerSpawnXz(None));
		world.insert_resource(NextState::<GameFlow>::Unchanged);
		world.insert_resource(NextState::<layer_stack::ActiveGenerationMode>::Unchanged);
		world.insert_resource(GameMode::default());
		world.insert_resource(PlaySession::None);
		world
			.run_system_once(crate::boot_shell)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(matches!(world.resource::<NextState<GameFlow>>(), NextState::Unchanged));
		anyhow::ensure!(world.get_resource::<crate::recovery::RecoveryToast>().is_some());
		Ok(())
	}

	#[test]
	fn world_loadout_uses_the_active_character() -> anyhow::Result<()> {
		let dir = tempfile::tempdir()?;
		let root = SaveRoot::at(dir.path());
		let id = CharacterId(11);
		let model = CharacterModel::new(id, "Roamer", CharacterAppearance::default());
		let inventory = Inventory::default();
		character_model_user::save(&root, &model)?;
		character_inventory_user::save(&root, id, &inventory)?;

		let mut world = World::new();
		world.insert_resource(root);
		world.insert_resource(ActiveCharacter { id });
		world
			.run_system_once(load_active_player_loadout)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let loadout = world
			.get_resource::<WorldPlayerLoadout>()
			.ok_or_else(|| anyhow::anyhow!("world enter did not insert a loadout"))?;
		assert_eq!(loadout.key, id.to_hex());
		assert_eq!(loadout.inventory.items, vec![InventoryItem::Fisticuffs]);
		assert!(loadout.inventory.weapons.is_empty());
		Ok(())
	}

	#[test]
	fn home_discovery_requests_spawn_selection_even_after_recovery() -> anyhow::Result<()> {
		let mut world = World::new();
		world.init_resource::<Messages<HomeMenuChoice>>();
		world.write_message(HomeMenuChoice::Discovery);
		world.insert_resource(NextState::<GameFlow>::Unchanged);
		world.insert_resource(NextState::<layer_stack::ActiveGenerationMode>::Unchanged);
		world.insert_resource(GameMode::default());
		world.insert_resource(PlaySession::None);
		world.insert_resource(crate::PlayerArrivalIntent::ResumeSaved);
		world
			.run_system_once(route_home_choice)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(*world.resource::<PlaySession>(), PlaySession::Discovery);
		assert_eq!(
			*world.resource::<crate::PlayerArrivalIntent>(),
			crate::PlayerArrivalIntent::Choose
		);
		assert!(matches!(
			world.resource::<NextState<GameFlow>>(),
			NextState::Pending(GameFlow::LoadingWorld)
		));
		Ok(())
	}

	#[test]
	fn the_removed_training_ground_route_stays_home() -> anyhow::Result<()> {
		let mut world = World::new();
		world.init_resource::<Messages<HomeMenuChoice>>();
		world.write_message(HomeMenuChoice::TrainingGround);
		world.insert_resource(NextState::<GameFlow>::Unchanged);
		world.insert_resource(NextState::<layer_stack::ActiveGenerationMode>::Unchanged);
		world.insert_resource(GameMode::default());
		world.insert_resource(PlaySession::None);
		world
			.run_system_once(route_home_choice)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(*world.resource::<PlaySession>(), PlaySession::None);
		assert!(matches!(world.resource::<NextState<GameFlow>>(), NextState::Unchanged));
		Ok(())
	}

	#[test]
	fn leave_from_discovery_clears_the_last_session_file() -> anyhow::Result<()> {
		let dir = tempfile::tempdir()?;
		let root = SaveRoot::at(dir.path());
		crate::recovery::write_last_session(&root, PlaySession::Discovery);
		let mut world = World::new();
		world.init_resource::<Messages<WorldPlaySessionEnded>>();
		world.insert_resource(root.clone());
		world.insert_resource(PlaySession::Discovery);
		world.insert_resource(GameMode::new("Elsewhere"));
		world.insert_resource(WorldSurfaceReady(true));
		world.insert_resource(SessionCapabilities::default());
		world.init_resource::<InputRouter>();
		world.init_resource::<Messages<RoutingEvent>>();
		world
			.run_system_once(clear_play_session)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		anyhow::ensure!(crate::recovery::read_last_session(&root).is_none());
		Ok(())
	}

	#[test]
	fn leave_drops_the_session() -> anyhow::Result<()> {
		let mut world = World::new();
		world.init_resource::<Messages<WorldPlaySessionEnded>>();
		world.insert_resource(PlaySession::Discovery);
		world.insert_resource(GameMode::new("Elsewhere"));
		world.insert_resource(WorldSurfaceReady(true));
		world.insert_resource(SessionCapabilities::default());
		world.init_resource::<InputRouter>();
		world.init_resource::<Messages<RoutingEvent>>();
		world
			.run_system_once(clear_play_session)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(*world.resource::<PlaySession>(), PlaySession::None);
		assert_eq!(world.resource::<GameMode>().label, "Discovery");
		assert!(!world.resource::<WorldSurfaceReady>().0);
		let ended = world.resource_mut::<Messages<WorldPlaySessionEnded>>().drain().count();
		assert_eq!(ended, 1, "leave should emit WorldPlaySessionEnded for Lubikan teardown");
		Ok(())
	}

	#[test]
	fn a_foreign_bag_is_never_saved_to_the_active_character() -> anyhow::Result<()> {
		let dir = tempfile::tempdir()?;
		let root = SaveRoot::at(dir.path());
		let id = CharacterId(7);
		character_inventory_user::save(&root, id, &Inventory::default())?;

		let foreign = WorldPlayerLoadout::new(
			"foreign",
			CharacterAppearance::default(),
			Inventory::with_starter_outfit(vec![InventoryItem::firearm(FirearmMesh::Bullpup)]),
		);
		assert!(!foreign.inventory.items.is_empty());
		let mut world = World::new();
		world.insert_resource(root.clone());
		world.insert_resource(ActiveCharacter { id });
		world.insert_resource(foreign);
		world
			.run_system_once(persist_changed_player_inventory)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;

		let loaded = character_inventory_user::load(&root, id)?;
		assert_eq!(loaded.items, vec![InventoryItem::Fisticuffs]);
		assert!(loaded.weapons.is_empty());
		assert!(loaded.items.iter().all(|item| item.firearm_mesh().is_none()));
		Ok(())
	}

	#[test]
	fn discovery_reads_the_active_character_files() -> anyhow::Result<()> {
		let dir = tempfile::tempdir()?;
		let root = SaveRoot::at(dir.path());
		let id = CharacterId(42);
		let model = CharacterModel::new(id, "Active", CharacterAppearance::default());
		let inventory = Inventory::default();
		character_model_user::save(&root, &model)?;
		character_inventory_user::save(&root, id, &inventory)?;

		let loadout = read_player_loadout(&root, id)?;
		assert_eq!(loadout.key, id.to_hex());
		assert_eq!(loadout.name, "Active");
		assert_eq!(loadout.inventory.items, vec![InventoryItem::Fisticuffs]);
		assert!(loadout.inventory.weapons.is_empty());
		assert_eq!(loadout.appearance.species_id(), model.appearance.species_id());
		Ok(())
	}

	#[test]
	fn persist_writes_the_live_bag() -> anyhow::Result<()> {
		let dir = tempfile::tempdir()?;
		let root = SaveRoot::at(dir.path());
		let id = CharacterId(7);
		let model = CharacterModel::new(id, "Live", CharacterAppearance::default());
		character_model_user::save(&root, &model)?;
		character_inventory_user::save(&root, id, &Inventory::default())?;

		let bag = Inventory::with_starter_outfit(vec![
			InventoryItem::clothing(
				ClothingMesh::Pants,
				ClothingMaterial::Cloth,
				ItemColor::Natural,
			),
			InventoryItem::firearm(FirearmMesh::Bullpup),
			InventoryItem::Fisticuffs,
		]);
		let mut world = World::new();
		world.insert_resource(root.clone());
		world.insert_resource(ActiveCharacter { id });
		world.insert_resource(WorldPlayerLoadout::new(
			id.to_hex(),
			CharacterAppearance::default(),
			bag.clone(),
		));
		world
			.run_system_once(persist_changed_player_inventory)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;

		let loaded = character_inventory_user::load(&root, id)?;
		assert_eq!(loaded, bag);
		assert_eq!(
			loaded.primary_weapon().and_then(InventoryItem::firearm_mesh),
			Some(FirearmMesh::Bullpup)
		);
		assert_eq!(loaded.items.iter().filter(|item| item.is_fisticuffs()).count(), 1);
		Ok(())
	}

	#[test]
	fn in_game_editor_writes_live_loadout() -> anyhow::Result<()> {
		let bag = Inventory::with_starter_outfit(vec![
			InventoryItem::clothing(
				ClothingMesh::Pants,
				ClothingMaterial::Cloth,
				ItemColor::Natural,
			),
			InventoryItem::firearm(FirearmMesh::Bullpup),
		]);
		let mut menu = CharacterMenuState::default();
		menu.0.inventory = Some(bag.clone());
		let mut world = World::new();
		world.insert_resource(CharacterEditorReturn::InGame);
		world.insert_resource(EditingCharacter { id: CharacterId(11) });
		world.insert_resource(CharacterEditBaseline::capture(&menu.0));
		world.insert_resource(menu);
		world
			.run_system_once(sync_world_loadout_from_editor)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;

		let loadout = world
			.get_resource::<WorldPlayerLoadout>()
			.ok_or_else(|| anyhow::anyhow!("loadout"))?;
		assert_eq!(
			loadout.inventory.primary_weapon().and_then(InventoryItem::firearm_mesh),
			Some(FirearmMesh::Bullpup)
		);
		Ok(())
	}

	#[test]
	fn live_lubikan_reorder_and_discard_preserve_charge_and_selected_identity() -> anyhow::Result<()>
	{
		use lubikans::{
			LubikanBodyOf, LubikanDefinition, LubikanDefinitionId, LubikanLedger, LubikanOrder,
		};
		use maybraid_controllers_core::{ActorTarget, InputSource};
		let mut ledger = LubikanLedger::default();
		let extra = ledger.ensure_owned(LubikanDefinition::new(
			LubikanDefinitionId::from_raw(5),
			20.0,
			5.0,
		));
		ledger.apply_to(extra, 9.0);
		assert!(ledger.select(Some(extra)));
		let mut menu = CharacterMenuState::default();
		menu.0.inventory = Some(Inventory::default());
		menu.0.lubikans = LubikanOrder::from_ledger(&ledger);
		let baseline = CharacterEditBaseline::capture(&menu.0);
		assert!(menu.0.lubikans.move_account(extra, -1));
		let mut world = World::new();
		let holder = world.spawn((lubikans::LubikanCharacter, ledger)).id();
		let owner = world.spawn(LubikanBodyOf(holder)).id();
		let mut router = InputRouter::default();
		router.assign_actor(InputSource::local_pad(), ActorTarget::new(owner));
		world.insert_resource(router);
		world.insert_resource(CharacterEditorReturn::InGame);
		world.insert_resource(EditingCharacter { id: CharacterId(11) });
		world.insert_resource(baseline.clone());
		world.insert_resource(menu);
		world
			.run_system_once(sync_world_loadout_from_editor)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let live = world.get::<LubikanLedger>(holder).ok_or_else(|| anyhow::anyhow!("ledger"))?;
		assert_eq!(live.iter().next().map(|account| account.id()), Some(extra));
		assert_eq!(live.selection().resolved(), extra);
		assert_eq!(live.equipped().charge().current(), 9.0);
		// Simulate a live charge update after opening: discard must restore only order.
		world
			.get_mut::<LubikanLedger>(holder)
			.ok_or_else(|| anyhow::anyhow!("ledger"))?
			.apply_to(extra, 2.0);
		baseline.restore_into(&mut world.resource_mut::<CharacterMenuState>().0);
		world
			.run_system_once(sync_world_loadout_from_editor)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let live = world.get::<LubikanLedger>(holder).ok_or_else(|| anyhow::anyhow!("ledger"))?;
		assert!(live.iter().next().is_some_and(|account| account.id().is_self()));
		assert_eq!(live.selection().resolved(), extra);
		assert_eq!(live.equipped().charge().current(), 11.0);
		Ok(())
	}

	#[test]
	fn pause_settings_copy_onto_the_sky_sun() -> anyhow::Result<()> {
		let mut world = World::new();
		world.insert_resource(InGameSettings {
			waypoints: Default::default(),
			map_overlay: true,
			map_focus: true,
			shadows: InGameShadowQuality::Low,
			visual_style: InGameVisualStyle::Impressionist,
		});
		world.insert_resource(ShadowQuality::High);
		world
			.run_system_once(sync_world_shadows)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(*world.resource::<ShadowQuality>(), ShadowQuality::Low);
		Ok(())
	}

	#[test]
	fn settings_visual_style_applies_until_env_wins() -> anyhow::Result<()> {
		let mut style = VisualStyleSetting::default();
		apply_settings_to_visual_style(&mut style, InGameVisualStyle::PrePostModern, None);
		assert_eq!(style.requested(), Some(VisualStyle::PrePostModern));
		apply_settings_to_visual_style(&mut style, InGameVisualStyle::Impressionist, None);
		assert_eq!(style.requested(), Some(VisualStyle::Impressionist));
		apply_settings_to_visual_style(
			&mut style,
			InGameVisualStyle::Retro,
			Some(VisualStyle::Native),
		);
		assert_eq!(style.requested(), Some(VisualStyle::Native));
		Ok(())
	}

	#[test]
	fn visual_style_readout_reports_resolution_and_env() -> anyhow::Result<()> {
		let mut style = VisualStyleSetting::default();
		style.set(VisualStyle::Impressionist);
		let readout = visual_style_readout(
			&style,
			UVec2::new(1920, 1080),
			1.0,
			Some(VisualStyle::Impressionist),
			VisualStyleProvenance::PendingAuto,
		);
		assert_eq!(
			readout,
			RenderScaleReadout {
				style: VisualStyle::Impressionist,
				effective_scale: 394.0 / 1080.0,
				window_physical: UVec2::new(1920, 1080),
				target_physical: UVec2::new(700, 394),
				env_override: Some(VisualStyle::Impressionist),
				auto_reason: None,
			}
		);

		use maybraid_world::VisualStyleAutoReason;
		let auto = visual_style_readout(
			&style,
			UVec2::new(1920, 1080),
			1.0,
			None,
			VisualStyleProvenance::AutoPicked(VisualStyleAutoReason::UnifiedMemoryBelow24GiB),
		);
		assert_eq!(auto.auto_reason, Some(VisualStyleAutoReason::UnifiedMemoryBelow24GiB));
		assert_eq!(auto.env_override, None);
		Ok(())
	}

	#[test]
	fn unsaved_host_picks_sharp_on_low_unified_memory() -> anyhow::Result<()> {
		use maybraid_world::{AdapterKind, VisualStyleAutoReason, VisualStyleSignals};

		let mut settings = InGameSettings {
			waypoints: Default::default(),
			map_overlay: true,
			map_focus: true,
			shadows: InGameShadowQuality::Off,
			visual_style: InGameVisualStyle::Native,
		};
		let signals = VisualStyleSignals {
			adapter_kind: AdapterKind::IntegratedGpu,
			name: "Apple M1".into(),
			window: UVec2::new(2560, 1600),
			cpu_cores: Some(8),
			memory_bytes: Some(16 * 1024 * 1024 * 1024),
			..VisualStyleSignals::default()
		};
		let mut provenance = VisualStyleProvenance::PendingAuto;
		let pick = provenance
			.apply_unsaved_default(&mut settings, &signals)
			.ok_or_else(|| anyhow::anyhow!("unsaved pick"))?;
		assert_eq!(pick.style, VisualStyle::Sharp);
		assert_eq!(pick.reason, VisualStyleAutoReason::UnifiedMemoryBelow24GiB);
		assert_eq!(settings.visual_style, InGameVisualStyle::Sharp);
		assert_eq!(
			provenance,
			VisualStyleProvenance::AutoPicked(VisualStyleAutoReason::UnifiedMemoryBelow24GiB)
		);

		settings.visual_style = InGameVisualStyle::Impressionist;
		let mut explicit = VisualStyleProvenance::Explicit;
		assert!(explicit.apply_unsaved_default(&mut settings, &signals).is_none());
		assert_eq!(settings.visual_style, InGameVisualStyle::Impressionist);
		assert!(provenance.apply_unsaved_default(&mut settings, &signals).is_none());
		Ok(())
	}

	#[test]
	fn start_closes_pause_only_from_the_pause_root() {
		use crate::{start_pause_target, WorldPause};

		assert_eq!(start_pause_target(WorldPause::Playing, false), Some(WorldPause::Menu));
		assert_eq!(start_pause_target(WorldPause::Playing, true), Some(WorldPause::Menu));
		assert_eq!(start_pause_target(WorldPause::Menu, false), Some(WorldPause::Playing));
		assert_eq!(start_pause_target(WorldPause::Menu, true), None);
	}

	fn start_pressed_world(pause: crate::WorldPause) -> (World, Entity, Entity) {
		let mut world = World::new();
		world.insert_resource(State::new(crate::GameFlow::World));
		world.insert_resource(State::new(pause));
		world.insert_resource(NextState::<crate::WorldPause>::Unchanged);
		let source = world.spawn_empty().id();
		let actor = world.spawn_empty().id();
		world.insert_resource(maybraid_virtual_pad_controller::PrimaryVirtualPad(source));
		let mut router = InputRouter::default();
		router.assign_actor(
			maybraid_controllers_core::InputSource::virtual_pad(source),
			maybraid_controllers_core::ActorTarget::new(actor),
		);
		world.insert_resource(router);
		world.init_resource::<Messages<RoutingEvent>>();
		world.add_observer(crate::toggle_world_pause);
		(world, source, actor)
	}

	fn press_start(world: &mut World, source: Entity, actor: Entity) -> anyhow::Result<()> {
		let input = world
			.resource::<InputRouter>()
			.route_shell(
				maybraid_controllers_core::InputSource::virtual_pad(source),
				maybraid_character_controller::CharacterIntent::InGameMenu,
			)
			.ok_or_else(|| anyhow::anyhow!("assigned shell route"))?;
		world.trigger(maybraid_character_controller::ActorIntentEvent { entity: actor, input });
		world.flush();
		Ok(())
	}

	#[test]
	fn downing_wins_a_same_frame_start_and_releases_only_primary_pause() -> anyhow::Result<()> {
		use maybraid_controllers_core::InputSource;
		let (mut world, pad, actor) = start_pressed_world(crate::WorldPause::Playing);
		let source = InputSource::virtual_pad(pad);
		let other = InputSource::virtual_pad(world.spawn_empty().id());
		world.resource_mut::<InputRouter>().set_source_paused(other, true);
		press_start(&mut world, pad, actor)?;
		assert!(world.resource::<InputRouter>().is_suspended(source));
		world
			.run_system_once(crate::yield_pause_to_respawn)
			.map_err(|e| anyhow::anyhow!("{e}"))?;
		assert!(matches!(*world.resource::<NextState<crate::WorldPause>>(), NextState::Unchanged));
		assert!(!world.resource::<InputRouter>().is_suspended(source));
		assert!(world.resource::<InputRouter>().is_suspended(other));
		world.insert_resource(State::new(crate::WorldPause::Menu));
		world
			.run_system_once(crate::yield_pause_to_respawn)
			.map_err(|e| anyhow::anyhow!("{e}"))?;
		assert!(matches!(
			*world.resource::<NextState<crate::WorldPause>>(),
			NextState::Pending(crate::WorldPause::Playing)
		));
		Ok(())
	}

	#[test]
	fn start_on_the_pause_root_unpauses() -> anyhow::Result<()> {
		let (mut world, source, actor) = start_pressed_world(crate::WorldPause::Menu);
		world.spawn((menu_screens::InGameScreen, menu_screens::MenuScreen));
		press_start(&mut world, source, actor)?;
		assert!(matches!(
			world.resource::<NextState<crate::WorldPause>>(),
			NextState::Pending(crate::WorldPause::Playing)
		));
		Ok(())
	}

	#[test]
	fn secondary_start_does_not_toggle_primary_shell() -> anyhow::Result<()> {
		let (mut world, _, _) = start_pressed_world(crate::WorldPause::Playing);
		let source = world.spawn_empty().id();
		let actor = world.spawn_empty().id();
		world.resource_mut::<InputRouter>().assign_actor(
			maybraid_controllers_core::InputSource::virtual_pad(source),
			maybraid_controllers_core::ActorTarget::new(actor),
		);
		press_start(&mut world, source, actor)?;
		assert!(matches!(world.resource::<NextState<crate::WorldPause>>(), NextState::Unchanged));
		Ok(())
	}

	#[test]
	fn start_in_the_character_editor_stays_with_the_editor() -> anyhow::Result<()> {
		let (mut world, source, actor) = start_pressed_world(crate::WorldPause::Menu);
		world.spawn((menu_playground::CharacterScreen, menu_screens::MenuScreen));
		press_start(&mut world, source, actor)?;
		assert!(matches!(world.resource::<NextState<crate::WorldPause>>(), NextState::Unchanged));
		Ok(())
	}

	#[test]
	fn pause_back_leaves_the_editor_to_its_leave_prompt() {
		let (mut world, source, _) = start_pressed_world(crate::WorldPause::Menu);
		let screen = world.spawn((menu_playground::CharacterScreen, menu_screens::MenuScreen)).id();
		world.add_observer(crate::shell_menu_back);
		world.trigger(menu_components::MenuBackRequested::new(screen, Some(source)));
		world.flush();
		assert_eq!(world.query::<&menu_screens::MenuShowRequest>().iter(&world).count(), 0);
	}
}
