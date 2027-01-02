//! Downed world-player retirement and POI-based replacement.

use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use character_inventory_user::InventoryUser;
use character_ragdoll::CharacterRagdollSystems;
use damage::{DamageSystems, DespawnAfter, Downed};
use durham::{DurhamSurface, TerrainCellLayout, WorldBaseTerrain};
use firearm_user::FirearmUser;
use firearms::WeaponTrigger;
use grenade_user::GrenadeUserSystems;
use maybraid_character_controller::ActorControlStatus;
use maybraid_spawns_player::{
	ActivatePlayerArrival, ArrivalReason, PlayerArrivalCompleted, PlayerArrivalIntent,
	PlayerArrivalPolicy, PlayerHandoffSystems,
};
use maybraid_virtual_pad_controller::PrimaryVirtualPad;
use mob_characters::{LOCAL_POI, SALOON_POI, URBAN_POI, VEGETATION_POI};
use mob_intelligence::PreySubject;
use player::{CameraFollow, Player as MaybraidPlayer, PlayerUse};
use player_camera::{CameraController, FollowCamera};
use poi_intelligence::{place_nearby, PoiId, PoiKind, PoiRegistry, PoiSystems};
use spotting_intelligence::SpotSubject;
use threat_intelligence::{Affiliations, ThreatSubject};
use world_player::{
	holding_elevation, player_spawn_point_at, ModePlayerPolicies, MoveWish,
	Player as VegetationPlayer, PlayerLifeEnded, PlayerLifeSet, PlayerSpawnXz, RespawnOrigin,
};

use layer_stack::ActiveGenerationMode;
use lod::{hcsg::HcsgDemand, LodJobCounter};
use maybraid_session::{ActorRetired, SessionLifecycleSystems, WorldGameplayEnabled};

use crate::control::strip_world_player_motor;
use crate::map_view::{MapPresentation, WorldMapView};
use crate::weapon::WorldPlayerAppearanceRequested;
use crate::{FirstWave, PlayerPositionWaypoints, WorldPlayerLoadout};

const MAP_OPEN_SECS: f32 = 0.18;

pub use maybraid_spawns_player::{
	reset_first_spawn_offer, PendingPlayerRespawn, PlayerChoseRespawnPoi, WorldPlayerRespawnConfig,
	WorldPlayerRespawnState,
};

#[derive(Component)]
struct PlayerDeathGlaze;

type DownedWorldPlayer<'a> = (
	Entity,
	&'a Transform,
	&'a mut LinearVelocity,
	Option<&'a InventoryUser>,
	Option<&'a ActorControlStatus>,
);

pub struct WorldPlayerLifecyclePlugin;

impl Plugin for WorldPlayerLifecyclePlugin {
	fn build(&self, app: &mut App) {
		maybraid_spawns_player::register_player_spawn_runtime(app);
		maybraid_spawns_placement::register_placement_runtime(app);
		maybraid_spawns_placement::register_placement_physics(app);
		maybraid_spawns_actors::register_actor_spawn_runtime(app);
		app.init_resource::<WorldMapView>()
			.add_message::<PlayerLifeEnded>()
			.add_message::<ActorRetired>()
			.configure_sets(
				Update,
				PlayerLifeSet::Resolve.before(player_camera::PlayerCameraSystems::Look),
			)
			.configure_sets(
				Update,
				(
					maybraid_spawns_placement::PlacementSystems::Poll,
					maybraid_spawns_actors::ActorSpawnSystems::Realize,
					PlayerHandoffSystems::Activate,
				)
					.chain(),
			)
			.add_systems(Startup, spawn_player_death_glaze)
			.add_systems(
				PostUpdate,
				queue_downed_world_player
					.after(DamageSystems::Down)
					.after(CharacterRagdollSystems::Handoff)
					.after(GrenadeUserSystems::Interrupt)
					.in_set(SessionLifecycleSystems::Notify),
			)
			.add_systems(
				Update,
				(
					crate::spawn_picker::sync_spawn_picker_sheet,
					crate::spawn_picker::refresh_spawn_picker_focus,
				)
					.chain()
					.in_set(maybraid_controllers_core::CaptureResolveSystems),
			)
			.add_systems(
				Update,
				(
					crate::first_wave::refresh_first_wave,
					queue_first_spawn_picker.after(crate::first_wave::refresh_first_wave),
					respawn_world_player
						.after(queue_first_spawn_picker)
						.after(maybraid_controllers_core::PadDeliverySystems)
						.after(maybraid_spawns_placement::PlacementSystems::Poll)
						.run_if(world_player_respawn_pending),
					apply_placement_outcomes
						.after(respawn_world_player)
						.after(maybraid_spawns_placement::PlacementSystems::Poll)
						.before(maybraid_spawns_actors::ActorSpawnSystems::Realize),
					request_world_appearance
						.after(maybraid_spawns_actors::ActorSpawnSystems::Realize),
					apply_player_activation.after(PlayerHandoffSystems::Activate),
					cancel_orphaned_placement.after(apply_placement_outcomes),
					close_orphaned_locked_respawn_map
						.after(respawn_world_player)
						.run_if(orphaned_locked_respawn_map),
					apply_camera_begin_life
						.after(apply_player_activation)
						.after(close_orphaned_locked_respawn_map),
				)
					.after(PoiSystems::Index)
					.in_set(PlayerLifeSet::Resolve),
			)
			.add_systems(Update, sync_player_death_glaze.after(respawn_world_player));
	}
}

fn spawn_player_death_glaze(mut commands: Commands) {
	commands.spawn((
		Name::new("player-death-glaze"),
		PlayerDeathGlaze,
		Node {
			position_type: PositionType::Absolute,
			left: Val::Px(0.0),
			top: Val::Px(0.0),
			width: Val::Percent(100.0),
			height: Val::Percent(100.0),
			..default()
		},
		BackgroundColor(death_glaze_color(0.0)),
		GlobalZIndex(i32::MAX - 4),
		Visibility::Hidden,
		Pickable::IGNORE,
	));
}

fn sync_player_death_glaze(
	gameplay: Res<WorldGameplayEnabled>,
	state: Res<WorldPlayerRespawnState>,
	map: Option<Res<WorldMapView>>,
	mut glaze: Query<(&mut BackgroundColor, &mut Visibility), With<PlayerDeathGlaze>>,
) {
	let Ok((mut color, mut visibility)) = glaze.single_mut() else {
		return;
	};
	let Some(pending) = state.pending.as_ref() else {
		color.0 = death_glaze_color(0.0);
		*visibility = Visibility::Hidden;
		return;
	};
	if pending.first_life || !gameplay.0 {
		color.0 = death_glaze_color(0.0);
		*visibility = Visibility::Hidden;
		return;
	}
	let map_open = map.is_some_and(|map| map.open);
	color.0 = death_glaze_color(death_glaze_alpha(&pending.timer, map_open));
	*visibility = Visibility::Visible;
}

fn queue_downed_world_player(
	config: Res<WorldPlayerRespawnConfig>,
	mode: Option<Res<State<ActiveGenerationMode>>>,
	policies: Option<Res<ModePlayerPolicies>>,
	mut state: ResMut<WorldPlayerRespawnState>,
	mut commands: Commands,
	mut loadout: Option<ResMut<WorldPlayerLoadout>>,
	primary: Option<Res<PrimaryVirtualPad>>,
	mut players: Query<DownedWorldPlayer<'_>, (With<VegetationPlayer>, Added<Downed>)>,
	mut retired: MessageWriter<ActorRetired>,
	bags: Query<&character_items::Inventory>,
) {
	for (player, transform, mut velocity, inventory, control) in &mut players {
		if !primary.as_deref().is_some_and(|primary| {
			control.and_then(|control| control.source()).and_then(|source| source.entity())
				== Some(primary.0)
		}) {
			continue;
		}
		let now = mode.as_deref().and_then(|mode| mode.get().mode_id());
		let ends_life = policies.as_deref().is_some_and(|policies| policies.respawn_ends_life(now));
		let origin = RespawnOrigin::began(now, ends_life);
		let reason = ArrivalReason::Death { at: transform.translation };
		state.begin_arrival(reason, origin, config.delay_secs);
		velocity.0 = Vec3::ZERO;
		if let Some(inventory) = inventory {
			if let (Some(loadout), Ok(bag)) = (loadout.as_deref_mut(), bags.get(inventory.bag)) {
				loadout.retarget_inventory(bag.clone());
			}
		}
		strip_world_player_motor(&mut commands, player);
		commands.entity(player).remove::<(
			VegetationPlayer,
			MaybraidPlayer,
			CameraFollow,
			PlayerUse,
			MoveWish,
			SpotSubject,
			ThreatSubject,
			Affiliations,
			PreySubject,
		)>();
		retired.write(ActorRetired::new(player));
	}
}

fn queue_first_spawn_picker(
	gameplay: Res<WorldGameplayEnabled>,
	spawn: Res<PlayerSpawnXz>,
	entry: Option<Res<PlayerArrivalIntent>>,
	mode: Option<Res<State<ActiveGenerationMode>>>,
	policies: Option<Res<ModePlayerPolicies>>,
	wave: Option<Res<FirstWave>>,
	demand: Option<Res<HcsgDemand>>,
	jobs: Option<Res<LodJobCounter>>,
	waypoints: Option<Res<PlayerPositionWaypoints>>,
	layout: Option<Res<TerrainCellLayout>>,
	base: Option<Res<WorldBaseTerrain>>,
	mut state: ResMut<WorldPlayerRespawnState>,
	mut commands: Commands,
	primary: Option<Res<PrimaryVirtualPad>>,
	players: Query<
		(
			Entity,
			&Transform,
			Option<&FirearmUser>,
			Option<&InventoryUser>,
			Option<&ActorControlStatus>,
		),
		With<VegetationPlayer>,
	>,
	mut triggers: Query<&mut WeaponTrigger>,
) {
	if !gameplay.0 || state.first_spawn_offered || state.pending.is_some() {
		return;
	}
	let entry = entry.as_deref().copied().unwrap_or_default();
	// Explicit recovery can restore a genuine trail without opening the picker.
	// Normal entry only uses the saved pose as the initial streaming center.
	let saved_resume = entry == PlayerArrivalIntent::ResumeSaved
		&& (waypoints.as_deref().is_some_and(|waypoints| waypoints.resume_pending)
			|| character_has_resume_trail(
				waypoints.as_deref(),
				layout.as_deref(),
				base.as_deref(),
			));
	if PlayerArrivalPolicy::skip_first_offer(spawn.0.is_some(), entry, saved_resume) {
		state.first_spawn_offered = true;
		return;
	}
	if waypoints.as_deref().is_some_and(|waypoints| waypoints.resume_pending) {
		return;
	}
	let ready = wave.as_deref().map(FirstWave::ready).unwrap_or_else(|| {
		FirstWave::sample(demand.as_deref(), jobs.map(|jobs| jobs.active()).unwrap_or(0)).ready()
	});
	let now = mode.as_deref().and_then(|mode| mode.get().mode_id());
	if !PlayerArrivalPolicy::offer_first_spawn(
		gameplay.0,
		state.first_spawn_offered,
		state.pending.is_some(),
		ready,
		policies.as_deref().is_some_and(|policies| policies.pick_first_spawn(now)),
	) {
		return;
	}
	let Some(primary) = primary.as_deref() else {
		return;
	};
	let Some((player, transform, firearm, inventory, _)) =
		players.iter().find(|(_, _, _, _, control)| {
			control.and_then(|control| control.source()).and_then(|source| source.entity())
				== Some(primary.0)
		})
	else {
		return;
	};
	state.first_spawn_offered = true;
	let identity = state.begin_arrival(
		ArrivalReason::FirstSpawn { at: transform.translation },
		RespawnOrigin::began(now, false),
		0.0,
	);
	info!(target: "world.spawn", request = identity.request.raw(),
		center = ?transform.translation, "opened first spawn selection");
	retire_startup_player(&mut commands, player, firearm, inventory, &mut triggers);
}

fn character_has_resume_trail(
	waypoints: Option<&PlayerPositionWaypoints>,
	layout: Option<&TerrainCellLayout>,
	base: Option<&WorldBaseTerrain>,
) -> bool {
	let (Some(waypoints), Some(layout), Some(base)) = (waypoints, layout, base) else {
		return false;
	};
	let center = layout.region_center_xz().xz();
	let default_spawn =
		player_spawn_point_at(center, holding_elevation(&base.0, center.x, center.y));
	waypoints.has_resume_trail(default_spawn)
}

fn retire_startup_player(
	commands: &mut Commands,
	player: Entity,
	firearm: Option<&FirearmUser>,
	inventory: Option<&InventoryUser>,
	triggers: &mut Query<&mut WeaponTrigger>,
) {
	if let Some(firearm) = firearm {
		if let Ok(mut trigger) = triggers.get_mut(firearm.held) {
			trigger.0 = false;
		}
		commands.entity(firearm.held).try_insert(DespawnAfter::seconds(0.0));
	}
	if let Some(inventory) = inventory {
		commands.entity(inventory.bag).try_despawn();
	}
	commands.entity(player).try_despawn();
}

/// Skip the mesh / material / surface params on the live combat path
/// ([#1209](https://github.com/ramate-io/maybraid/issues/1209)).
/// Death takes precedence over a simultaneous pause. First arrival is
/// independent and may have its own menu policy.
pub fn death_picker_pending(state: Option<Res<WorldPlayerRespawnState>>) -> bool {
	state.as_deref().and_then(|s| s.pending.as_ref()).is_some_and(|p| !p.first_life)
}

fn world_player_respawn_pending(state: Res<WorldPlayerRespawnState>) -> bool {
	state.pending.is_some()
}

/// A locked picker with no pending respawn is leftover UI, not a spawn.
fn orphaned_locked_respawn_map(
	state: Res<WorldPlayerRespawnState>,
	map: Res<WorldMapView>,
) -> bool {
	state.pending.is_none() && map.close_locked
}

fn close_orphaned_locked_respawn_map(
	primary: Option<Res<PrimaryVirtualPad>>,
	live_player: Query<&ActorControlStatus, With<VegetationPlayer>>,
	mut map: ResMut<WorldMapView>,
) {
	if !primary.as_deref().is_some_and(|primary| {
		live_player
			.iter()
			.any(|status| status.source().and_then(|source| source.entity()) == Some(primary.0))
	}) {
		return;
	}
	if map.close_locked {
		map.close();
	}
}

/// A mode that keeps the player respawns near a POI. A mode whose policy ends
/// the life replaces the body where it fell and writes [`PlayerLifeEnded`].
/// Leaving that mode mid-respawn replaces the body at once and ends nothing.
#[allow(clippy::too_many_arguments)]
fn respawn_world_player(
	time: Res<Time>,
	gameplay: Res<WorldGameplayEnabled>,
	config: Res<WorldPlayerRespawnConfig>,
	registry: Res<PoiRegistry>,
	surface: DurhamSurface,
	mode: Option<Res<State<ActiveGenerationMode>>>,
	mut ended: MessageWriter<PlayerLifeEnded>,
	mut chosen: MessageReader<PlayerChoseRespawnPoi>,
	primary: Option<Res<PrimaryVirtualPad>>,
	live_player: Query<&ActorControlStatus, With<VegetationPlayer>>,
	mut state: ResMut<WorldPlayerRespawnState>,
	mut map: ResMut<WorldMapView>,
	presentation: Option<Res<MapPresentation>>,
	mut commands: Commands,
) {
	let now = mode.as_deref().and_then(|mode| mode.get().mode_id());
	let abandoned = state.pending.as_ref().is_some_and(|pending| pending.origin.abandoned(now));
	if !gameplay.0 && !abandoned {
		return;
	}
	let primary_alive = primary.as_deref().is_some_and(|primary| {
		live_player
			.iter()
			.any(|status| status.source().and_then(|source| source.entity()) == Some(primary.0))
	});
	if primary_alive {
		// First-life despawn is still in flight this frame.
		if !state.pending.as_ref().is_some_and(|pending| pending.first_life) {
			// Only the death picker is locked. A player-toggled map must stay open.
			if map.close_locked {
				map.close();
			}
			state.pending = None;
			return;
		}
	}
	let last_poi = state.last_poi;
	let Some(pending) = state.pending.as_mut() else {
		return;
	};
	pending.timer.tick(time.delta());

	if pending.origin.replace_in_place(now) {
		if !pending.timer.is_finished() && !pending.origin.replace_immediately(now) {
			return;
		}
		let death_at = pending.death_at;
		let origin = pending.origin;
		let identity = pending.identity();
		if origin.ends_life(now) {
			ended.write(PlayerLifeEnded);
		}
		let Some(attempt) = state.begin_placement(identity) else {
			return;
		};
		let request = maybraid_spawns_placement::ResolvePlacement::humanoid(
			identity,
			attempt,
			maybraid_spawns_player::ArrivalDestination::DeathInPlace(death_at),
			death_at,
		);
		match request.realize(&registry, &surface) {
			Ok(placement) => {
				commands.queue(move |world: &mut World| {
					if let Some(mut messages) = world
						.get_resource_mut::<Messages<maybraid_spawns_placement::ResolvePlacement>>()
					{
						messages.write(request);
					}
					world
						.resource_mut::<maybraid_spawns_placement::PlacementWork>()
						.insert(placement);
				});
			}
			Err(failed) => {
				let _ = state.note_placement_failed(identity);
				commands.queue(move |world: &mut World| {
					if let Some(mut messages) = world
						.get_resource_mut::<Messages<maybraid_spawns_placement::PlacementFailed>>()
					{
						messages.write(failed);
					}
				});
			}
		}
		return;
	}

	if !pending.map_opened
		&& (pending.first_life
			|| pending.timer.elapsed_secs() >= MAP_OPEN_SECS
			|| pending.timer.is_finished())
	{
		open_respawn_picker(pending, &mut map, &registry, &config, last_poi);
	} else if pending.map_opened {
		refresh_picker_candidates(pending, &map, &registry, &config, last_poi);
	}

	let Some(choice) = chosen.read().next().copied() else {
		return;
	};
	if !choice.matches(pending.identity()) {
		return;
	}
	let fallback_at = pending.fallback_at;
	let identity = pending.identity();
	let destination = choice.destination();
	if let Some(id) = destination.poi() {
		state.last_poi = Some(id);
	}
	let Some(attempt) = state.begin_placement(identity) else {
		return;
	};
	if let Some(id) = destination.poi() {
		if let Some(record) = registry.get(id) {
			let label = presentation
				.as_deref()
				.and_then(|presentation| presentation.poi_label(id))
				.unwrap_or_else(|| record.kind.name());
			info!(
				target: "world.spawn",
				request = identity.request.raw(), attempt = attempt.raw(), poi = id.0,
				%label, kind = record.kind.name(), point = ?record.position,
				radius = record.arrival_radius, support = ?record.support,
				"selected spawn POI"
			);
		} else {
			info!(target: "world.spawn", request = identity.request.raw(), attempt = attempt.raw(),
				poi = id.0, "selected POI is no longer in the registry");
		}
	}
	let request = maybraid_spawns_placement::ResolvePlacement::humanoid(
		choice.identity,
		attempt,
		destination,
		fallback_at,
	);
	match request.realize(&registry, &surface) {
		Ok(placement) => {
			commands.queue(move |world: &mut World| {
				if let Some(mut messages) = world
					.get_resource_mut::<Messages<maybraid_spawns_placement::ResolvePlacement>>()
				{
					messages.write(request);
				}
				world
					.resource_mut::<maybraid_spawns_placement::PlacementWork>()
					.insert(placement);
			});
		}
		Err(failed) => {
			log_placement_rejection(&failed);
			let _ = state.note_placement_failed(identity);
			commands.queue(move |world: &mut World| {
				if let Some(mut messages) =
					world.get_resource_mut::<Messages<maybraid_spawns_placement::PlacementFailed>>()
				{
					messages.write(failed);
				}
			});
		}
	}
}

fn log_placement_rejection(failed: &maybraid_spawns_placement::PlacementFailed) {
	info!(
		target: "world.spawn",
		request = failed.identity.request.raw(), attempt = failed.attempt.raw(),
		reason = ?failed.reason, "spawn point rejected"
	);
}

fn apply_placement_outcomes(
	loadout: Option<Res<WorldPlayerLoadout>>,
	mode: Option<Res<State<ActiveGenerationMode>>>,
	mut ready: MessageReader<maybraid_spawns_placement::PlacementReady>,
	mut failed: MessageReader<maybraid_spawns_placement::PlacementFailed>,
	mut state: ResMut<WorldPlayerRespawnState>,
	mut spawn: MessageWriter<maybraid_spawns_actors::SpawnActor>,
) {
	let now = mode.as_deref().and_then(|mode| mode.get().mode_id());
	for failed in failed.read() {
		if state.accepts_placement(failed.identity, failed.attempt) {
			log_placement_rejection(failed);
			let _ = state.note_placement_failed(failed.identity);
		}
	}
	for ready in ready.read() {
		if !ready.support_ready || !state.accepts_identity(ready.identity) {
			continue;
		}
		if !state.accept_placement(ready.identity, ready.attempt) {
			continue;
		}
		let Some(pending) = state.pending.as_ref() else {
			continue;
		};
		info!(
			target: "world.spawn",
			request = ready.identity.request.raw(), attempt = ready.attempt.raw(),
			position = ?ready.position, policy = ?ready.policy, "validated spawn point"
		);
		spawn.write(request_world_actor(
			loadout.as_deref(),
			pending.origin,
			now,
			ready.identity,
			ready.attempt,
			ready.position,
			ready.policy.interior(),
		));
	}
}

fn request_world_appearance(
	mut spawned: MessageReader<maybraid_spawns_actors::ActorSpawned>,
	mut commands: Commands,
) {
	for spawned in spawned.read() {
		if spawned.dress {
			commands.entity(spawned.actor).insert(WorldPlayerAppearanceRequested);
		}
	}
}

fn apply_player_activation(
	mut activations: MessageReader<ActivatePlayerArrival>,
	mut completed: MessageWriter<PlayerArrivalCompleted>,
	mut map: ResMut<WorldMapView>,
	mut commands: Commands,
) {
	for activation in activations.read() {
		crate::control::apply_world_player_motor(&mut commands, activation.actor);
		close_respawn_map(&mut map);
		completed.write(PlayerArrivalCompleted::from_activation(*activation));
	}
}

fn cancel_orphaned_placement(
	state: Res<WorldPlayerRespawnState>,
	mut work: ResMut<maybraid_spawns_placement::PlacementWork>,
) {
	work.retain_attempt(state.pending_identity(), state.pending_attempt());
}

fn open_respawn_picker(
	pending: &mut PendingPlayerRespawn,
	map: &mut WorldMapView,
	registry: &PoiRegistry,
	config: &WorldPlayerRespawnConfig,
	last_poi: Option<PoiId>,
) {
	refresh_picker_candidates(pending, map, registry, config, last_poi);
	pending.stick_resting = true;
	pending.map_opened = true;
	map.open_at(pending.death_at.xz(), true);
}

fn refresh_picker_candidates(
	pending: &mut PendingPlayerRespawn,
	map: &WorldMapView,
	registry: &PoiRegistry,
	config: &WorldPlayerRespawnConfig,
	last_poi: Option<PoiId>,
) {
	pending.fallback_at = place_nearby(
		Some(registry),
		pending.death_at,
		config.nearby_query(),
		Some(&config.interests),
		last_poi,
		fallback_seed(pending.death_at),
		config.fallback,
	)
	.position;
	registry.collect_nearby_in(
		pending.death_at,
		config.picker_query(map.height),
		&config.interests,
		last_poi.as_slice(),
		&mut pending.picker_nearby_scratch,
	);
	let ids = prefer_building_poi_ids(&pending.picker_nearby_scratch, registry, pending.death_at);
	let revision = registry.membership_revision();
	if pending.registry_revision != revision || pending.candidates != ids {
		pending.registry_revision = revision;
		pending.candidates = ids;
	}
	pending.validate_highlight(registry);
}

fn fallback_seed(death_at: Vec3) -> u64 {
	u64::from(death_at.x.to_bits()) ^ u64::from(death_at.z.to_bits()).wrapping_shl(1)
}

fn close_respawn_map(map: &mut WorldMapView) {
	map.request_begin_life();
	if map.close_locked {
		map.close();
	}
}

fn apply_camera_begin_life(
	mut map: ResMut<WorldMapView>,
	mut cameras: Query<&mut CameraController, With<FollowCamera>>,
) {
	if !map.begin_life {
		return;
	}
	map.begin_life = false;
	for mut controller in &mut cameras {
		controller.begin_life();
	}
}

fn xz_distance(a: Vec3, b: Vec3) -> f32 {
	(a.xz() - b.xz()).length()
}

fn request_world_actor(
	loadout: Option<&WorldPlayerLoadout>,
	origin: RespawnOrigin,
	now: Option<std::any::TypeId>,
	identity: maybraid_spawns_player::SpawnIdentity,
	attempt: maybraid_spawns_player::PlacementAttempt,
	position: Vec3,
	interior: bool,
) -> maybraid_spawns_actors::SpawnActor {
	let mut request =
		maybraid_spawns_actors::SpawnActor::player_body(identity, attempt, position, interior);
	if let Some(loadout) = loadout {
		request = request.with_appearance(loadout.appearance.clone(), !origin.ends_life(now));
	}
	request
}

fn death_glaze_alpha(timer: &Timer, map_open: bool) -> f32 {
	if map_open {
		return 0.12;
	}
	let fade_in = (timer.elapsed_secs() / MAP_OPEN_SECS).clamp(0.0, 1.0);
	0.68 * fade_in
}

fn death_glaze_color(alpha: f32) -> Color {
	Color::srgba(0.2, 0.005, 0.025, alpha)
}

const MAX_VEGETATION_RESPAWN: usize = 4;

fn is_building_poi(kind: PoiKind) -> bool {
	kind == LOCAL_POI || kind == URBAN_POI || kind == SALOON_POI
}

fn prefer_building_poi_ids(ids: &[PoiId], registry: &PoiRegistry, death_at: Vec3) -> Vec<PoiId> {
	let nearer =
		|a: &(PoiId, f32), b: &(PoiId, f32)| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0));
	let mut buildings = Vec::new();
	let mut groves = Vec::new();
	let mut trees = Vec::new();
	let mut other = Vec::new();
	for id in ids {
		let record = registry.get(*id).expect("picker ids are indexed");
		let entry = (*id, xz_distance(death_at, record.position));
		if is_building_poi(record.kind) {
			buildings.push(entry);
		} else if record.kind == VEGETATION_POI && record.global {
			groves.push(entry);
		} else if record.kind == VEGETATION_POI {
			trees.push(entry);
		} else {
			other.push(entry);
		}
	}
	buildings.sort_by(nearer);
	groves.sort_by(nearer);
	other.sort_by(nearer);
	trees.sort_by(nearer);
	trees.truncate(MAX_VEGETATION_RESPAWN);
	buildings.extend(groves);
	buildings.extend(other);
	buildings.extend(trees);
	buildings.into_iter().map(|(id, _)| id).collect()
}

#[cfg(test)]
mod tests {
	use super::*;

	fn mark_primary(world: &mut World, player: Entity) {
		let source = if let Some(primary) = world.get_resource::<PrimaryVirtualPad>() {
			primary.0
		} else {
			let source = world.spawn_empty().id();
			world.insert_resource(PrimaryVirtualPad(source));
			source
		};
		world.entity_mut(player).insert(ActorControlStatus::assigned(
			maybraid_controllers_core::InputSource::virtual_pad(source),
		));
	}
	use crate::{FirstWave, UnitXTile};
	use bevy::ecs::system::RunSystemOnce;
	use bevy::shape::Aabb3d;
	use durham::TerrainCellLayout;
	use layer_stack::GenerationMode;
	use lod::hcsg::{spawn_worker, HcsgClass, HcsgStorage};
	use maybraid_spawns_placement::PoiPlacementPolicy;
	use maybraid_spawns_player::{map_flick_dir, nearest_in_direction, SpawnPickerSheet};
	use maybraid_virtual_pad_controller::{
		PadButton, PadDevices, PrimaryVirtualPad, VirtualPad, VirtualPadController, VirtualPadEvent,
	};
	use poi_intelligence::NearbyFallback;
	use poi_intelligence::PoiRecord;
	use world_player::{
		AwaitingTerrainSurface, CharacterLocomotion, OffTerrainAnchor, WorldBaseTerrain,
	};

	#[test]
	fn fallback_respawn_moves_away_from_the_death_point() {
		let death = Vec3::new(10.0, 4.0, -5.0);
		let config = WorldPlayerRespawnConfig::default();
		let placed = poi_intelligence::place_nearby(
			None,
			death,
			config.nearby_query(),
			None,
			None,
			42,
			config.fallback,
		);
		let distance = (placed.position - death).xz().length();
		assert!((config.fallback.min_radius..=config.fallback.max_radius).contains(&distance));
		assert_eq!(placed.position.y, death.y);
		assert!(placed.poi.is_none());
	}

	#[test]
	fn player_respawn_prefers_urban_pois() {
		let interests = WorldPlayerRespawnConfig::default().interests;
		assert_eq!(interests.weight(SALOON_POI), Some(1.7));
		assert_eq!(interests.weight(LOCAL_POI), Some(1.6));
		assert_eq!(interests.weight(URBAN_POI), Some(1.55));
		assert!(interests.weight(VEGETATION_POI).is_some_and(|weight| weight < 0.5));
	}

	fn registry_from_records(records: &[poi_intelligence::PoiRecord]) -> PoiRegistry {
		let mut registry = PoiRegistry::default();
		for record in records {
			let poi = poi_intelligence::Poi::new(record.id, record.kind)
				.with_arrival_radius(record.arrival_radius)
				.with_salience(record.salience);
			registry
				.upsert(record.entity, poi, record.position, record.local, record.global)
				.expect("test poi");
		}
		registry
	}

	#[test]
	fn respawn_picker_keeps_buildings_ahead_of_a_few_trees() {
		let death = Vec3::new(0.0, 1.0, 0.0);
		let mut records = vec![poi_intelligence::PoiRecord {
			id: PoiId(1),
			entity: Entity::from_bits(1),
			kind: LOCAL_POI,
			position: Vec3::new(90.0, 1.0, 0.0),
			arrival_radius: 6.0,
			support: poi_intelligence::PoiSupport::Terrain,
			salience: 1.0,
			local: true,
			global: false,
		}];
		for index in 0..6u64 {
			records.push(poi_intelligence::PoiRecord {
				id: PoiId(10 + index),
				entity: Entity::from_bits(10 + index),
				kind: VEGETATION_POI,
				position: Vec3::new(70.0 + index as f32 * 4.0, 1.0, 0.0),
				arrival_radius: 4.0,
				support: poi_intelligence::PoiSupport::Terrain,
				salience: 1.0,
				local: true,
				global: false,
			});
		}
		let registry = registry_from_records(&records);
		let ids = records.iter().map(|record| record.id).collect::<Vec<_>>();
		let ordered = prefer_building_poi_ids(&ids, &registry, death);
		assert_eq!(registry.get(ordered[0]).expect("ordered").kind, LOCAL_POI);
		assert_eq!(
			ordered
				.iter()
				.filter(|id| {
					let record = registry.get(**id).expect("ordered");
					record.kind == VEGETATION_POI && !record.global
				})
				.count(),
			MAX_VEGETATION_RESPAWN
		);
	}

	#[test]
	fn respawn_picker_keeps_named_groves_outside_the_tree_cap() {
		let death = Vec3::ZERO;
		let mut records = Vec::new();
		for index in 0..6u64 {
			records.push(poi_intelligence::PoiRecord {
				id: PoiId(10 + index),
				entity: Entity::from_bits(10 + index),
				kind: VEGETATION_POI,
				position: Vec3::new(70.0 + index as f32 * 4.0, 1.0, 0.0),
				arrival_radius: 4.0,
				support: poi_intelligence::PoiSupport::Terrain,
				salience: 0.55,
				local: true,
				global: false,
			});
		}
		records.push(poi_intelligence::PoiRecord {
			id: PoiId(99),
			entity: Entity::from_bits(99),
			kind: VEGETATION_POI,
			position: Vec3::new(0.0, 1.0, 280.0),
			arrival_radius: 24.0,
			support: poi_intelligence::PoiSupport::Terrain,
			salience: 1.25,
			local: false,
			global: true,
		});
		let registry = registry_from_records(&records);
		let ids = records.iter().map(|record| record.id).collect::<Vec<_>>();
		let ordered = prefer_building_poi_ids(&ids, &registry, death);
		assert!(ordered.contains(&PoiId(99)));
		assert_eq!(
			ordered
				.iter()
				.filter(|id| {
					let record = registry.get(**id).expect("ordered");
					record.kind == VEGETATION_POI && !record.global
				})
				.count(),
			MAX_VEGETATION_RESPAWN
		);
	}

	#[test]
	#[ignore]
	fn respawn_picker_refresh_timing() {
		use poi_intelligence::{NearbyChoice, NearbyQuery};

		const POI_COUNT: usize = 256;
		const REFRESHES: usize = 2_000;
		const RADIUS: f32 = 480.0;
		let death = Vec3::new(12.0, 8.0, -4.0);
		let interests = WorldPlayerRespawnConfig::default().interests;
		let query =
			NearbyQuery { radius: RADIUS, min_radius: 60.0, choice: NearbyChoice::Weighted };

		let mut registry = PoiRegistry::default();
		for index in 0..POI_COUNT {
			let id = PoiId(index as u64 + 1);
			let angle = (index as f32 / POI_COUNT as f32) * core::f32::consts::TAU;
			let position = death + Vec3::new(angle.cos() * 200.0, 0.0, angle.sin() * 200.0);
			let kind = if index % 5 == 0 {
				URBAN_POI
			} else if index % 3 == 0 {
				VEGETATION_POI
			} else {
				LOCAL_POI
			};
			let global = index % 11 == 0;
			let poi = poi_intelligence::Poi::new(id, kind).with_arrival_radius(8.0);
			registry
				.upsert(Entity::from_bits(index as u64 + 1), poi, position, true, global)
				.expect("upsert poi");
		}

		fn prefer_building_pois_records(
			records: Vec<poi_intelligence::PoiRecord>,
			death_at: Vec3,
		) -> Vec<PoiId> {
			let nearer = |a: &poi_intelligence::PoiRecord, b: &poi_intelligence::PoiRecord| {
				xz_distance(death_at, a.position)
					.total_cmp(&xz_distance(death_at, b.position))
					.then_with(|| a.id.cmp(&b.id))
			};
			let mut buildings = Vec::new();
			let mut groves = Vec::new();
			let mut trees = Vec::new();
			let mut other = Vec::new();
			for record in records {
				if is_building_poi(record.kind) {
					buildings.push(record);
				} else if record.kind == VEGETATION_POI && record.global {
					groves.push(record);
				} else if record.kind == VEGETATION_POI {
					trees.push(record);
				} else {
					other.push(record);
				}
			}
			buildings.sort_by(nearer);
			groves.sort_by(nearer);
			other.sort_by(nearer);
			trees.sort_by(nearer);
			trees.truncate(MAX_VEGETATION_RESPAWN);
			buildings.extend(groves);
			buildings.extend(other);
			buildings.extend(trees);
			buildings.into_iter().map(|record| record.id).collect()
		}

		let mut scratch = Vec::new();
		let clone_start = std::time::Instant::now();
		for _ in 0..REFRESHES {
			let records = registry.nearby_in(death, query, &interests, &[]);
			let ids = prefer_building_pois_records(records, death);
			std::hint::black_box(ids);
		}
		let clone_elapsed = clone_start.elapsed();

		let id_start = std::time::Instant::now();
		for _ in 0..REFRESHES {
			registry.collect_nearby_in(death, query, &interests, &[], &mut scratch);
			let ordered = prefer_building_poi_ids(&scratch, &registry, death);
			std::hint::black_box(ordered);
		}
		let id_elapsed = id_start.elapsed();

		eprintln!(
			"respawn_picker_refresh_timing: {POI_COUNT} pois × {REFRESHES} refreshes — nearby_in+prefer_records {:?}, collect+prefer_building_poi_ids {:?}",
			clone_elapsed, id_elapsed,
		);
	}

	#[test]
	fn respawn_queries_skip_the_fallback_ring_and_cover_the_map() {
		let config = WorldPlayerRespawnConfig {
			poi_radius: 80.0,
			fallback: NearbyFallback::new(12.0, 30.0),
			..WorldPlayerRespawnConfig::default()
		};
		assert_eq!(config.nearby_query().min_radius, config.fallback.min_radius);
		assert_eq!(config.nearby_query().radius, config.poi_radius);
		assert!(config.picker_query(200.0).radius > config.poi_radius);
		assert_eq!(config.picker_query(10.0).radius, config.poi_radius);
	}

	#[test]
	fn death_glaze_fades_in_and_holds_a_map_vignette() {
		let mut timer = Timer::from_seconds(4.0, TimerMode::Once);
		assert_eq!(death_glaze_alpha(&timer, false), 0.0);
		timer.tick(std::time::Duration::from_secs_f32(0.5));
		assert!((death_glaze_alpha(&timer, false) - 0.68).abs() < 1e-5);
		timer.tick(std::time::Duration::from_secs_f32(3.4));
		assert!((death_glaze_alpha(&timer, false) - 0.68).abs() < 1e-5);
		assert!((death_glaze_alpha(&timer, true) - 0.12).abs() < 1e-5);
	}

	#[test]
	fn downed_player_is_retired_and_queues_a_replacement() -> anyhow::Result<()> {
		let mut world = World::new();
		world.init_resource::<WorldPlayerRespawnConfig>();
		world.init_resource::<WorldPlayerRespawnState>();
		world.init_resource::<Messages<ActorRetired>>();
		let held = world.spawn(WeaponTrigger(true)).id();
		let live_inventory = character_items::Inventory {
			items: vec![character_items::InventoryItem::Fisticuffs],
			weapons: vec![0.into()],
			..default()
		};
		let bag = world.spawn(live_inventory.clone()).id();
		world.insert_resource(WorldPlayerLoadout::new(
			"retirement-inventory",
			characters::CharacterAppearance::default(),
			character_items::Inventory::default(),
		));
		let source_entity = world.spawn_empty().id();
		world.insert_resource(PrimaryVirtualPad(source_entity));
		let player = world
			.spawn((
				VegetationPlayer,
				MaybraidPlayer,
				CameraFollow,
				Transform::from_xyz(3.0, 4.0, 5.0),
				LinearVelocity(Vec3::X),
				FirearmUser::holding(held),
				InventoryUser::carrying(bag),
				ActorControlStatus::assigned(maybraid_controllers_core::InputSource::virtual_pad(
					source_entity,
				)),
				Downed { source: None, point: Vec3::ZERO, at: 0.0 },
			))
			.id();

		world
			.run_system_once(queue_downed_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;

		assert!(world.get::<VegetationPlayer>(player).is_none());
		assert!(world.get::<MaybraidPlayer>(player).is_none());
		assert_eq!(
			world.get::<LinearVelocity>(player).map(|velocity| velocity.0),
			Some(Vec3::ZERO)
		);
		assert!(
			world.get::<FirearmUser>(player).is_some(),
			"item teardown is gameplay's ActorRetired coordinator"
		);
		assert!(world.entities().contains(bag));
		assert_eq!(
			world.resource::<WorldPlayerLoadout>().inventory,
			live_inventory,
			"capture current bag mutations before item teardown and body replacement"
		);
		let pending = &world.resource::<WorldPlayerRespawnState>().pending;
		assert!(pending.is_some());
		let notices: Vec<_> = world.resource_mut::<Messages<ActorRetired>>().drain().collect();
		assert_eq!(notices, vec![ActorRetired::new(player)]);
		Ok(())
	}

	#[test]
	fn secondary_downed_actor_does_not_start_primary_respawn() -> anyhow::Result<()> {
		let mut world = World::new();
		world.init_resource::<WorldPlayerRespawnConfig>();
		world.init_resource::<WorldPlayerRespawnState>();
		world.init_resource::<Messages<ActorRetired>>();
		let primary_source = world.spawn_empty().id();
		let secondary_source = world.spawn_empty().id();
		world.insert_resource(PrimaryVirtualPad(primary_source));
		let secondary = world
			.spawn((
				VegetationPlayer,
				Transform::IDENTITY,
				LinearVelocity(Vec3::X),
				ActorControlStatus::assigned(maybraid_controllers_core::InputSource::virtual_pad(
					secondary_source,
				)),
				Downed { source: None, point: Vec3::ZERO, at: 0.0 },
			))
			.id();
		world
			.run_system_once(queue_downed_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(world.get::<VegetationPlayer>(secondary).is_some());
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_none());
		assert_eq!(
			world.get::<LinearVelocity>(secondary).map(|velocity| velocity.0),
			Some(Vec3::X)
		);
		assert_eq!(world.resource_mut::<Messages<ActorRetired>>().drain().count(), 0);
		Ok(())
	}

	struct EndsLife;
	struct OtherMode;

	impl GenerationMode for EndsLife {}
	impl GenerationMode for OtherMode {}

	fn respawn_world(timer_secs: f32, gameplay: bool, still_there: bool) -> World {
		let mut world = World::new();
		world.insert_resource(WorldPlayerRespawnConfig { delay_secs: timer_secs, ..default() });
		let began = Some(std::any::TypeId::of::<EndsLife>());
		let mut state = WorldPlayerRespawnState::default();
		state.begin_arrival(
			ArrivalReason::Death { at: Vec3::new(3.0, 4.0, 5.0) },
			RespawnOrigin::began(began, true),
			timer_secs,
		);
		world.insert_resource(state);
		world.insert_resource(Time::<()>::default());
		world.insert_resource(WorldGameplayEnabled(gameplay));
		world.init_resource::<WorldMapView>();
		world.init_resource::<SpawnPickerSheet>();
		world.init_resource::<maybraid_spawns_placement::PlacementWork>();
		world.init_resource::<maybraid_spawns_placement::PlacementSupport>();
		world.init_resource::<Messages<maybraid_spawns_placement::ResolvePlacement>>();
		world.init_resource::<Messages<maybraid_spawns_placement::PlacementReady>>();
		world.init_resource::<Messages<maybraid_spawns_placement::PlacementFailed>>();
		world.init_resource::<Messages<maybraid_spawns_placement::CancelPlacement>>();
		world.init_resource::<Messages<maybraid_spawns_player::ActivatePlayerArrival>>();
		world.init_resource::<Messages<maybraid_spawns_player::ArrivalActorReady>>();
		world.init_resource::<Messages<maybraid_spawns_player::ArrivalActorFailed>>();
		world.init_resource::<Messages<maybraid_spawns_player::PlayerArrivalCompleted>>();
		world.init_resource::<Messages<maybraid_spawns_player::PlayerArrivalFailed>>();
		world.init_resource::<Messages<maybraid_spawns_actors::SpawnActor>>();
		world.init_resource::<Messages<maybraid_spawns_actors::ActorSpawned>>();
		world.init_resource::<Messages<maybraid_spawns_actors::ActorSpawnFailed>>();
		world.init_resource::<Messages<PlayerChoseRespawnPoi>>();
		world.init_resource::<PoiRegistry>();
		world.init_resource::<CharacterLocomotion>();
		world.init_resource::<HcsgStorage>();
		world.init_resource::<TerrainCellLayout>();
		world.insert_resource(WorldBaseTerrain(durham::BaseTerrainNoise::from_config(
			&durham::TerrainConfig::new(42),
		)));
		world.init_resource::<Assets<Mesh>>();
		world.init_resource::<Assets<StandardMaterial>>();
		world.init_resource::<Messages<PlayerLifeEnded>>();
		world.insert_resource(State::new(if still_there {
			ActiveGenerationMode::of::<EndsLife>()
		} else {
			ActiveGenerationMode::of::<OtherMode>()
		}));
		world.insert_resource(crate::WorldPlayerLoadout::new(
			"life",
			characters::CharacterAppearance::default(),
			character_items::Inventory::default(),
		));
		world
	}

	#[test]
	fn only_a_death_takes_over_the_pause_menu() -> anyhow::Result<()> {
		let mut world = respawn_world(0.3, true, false);
		assert!(
			world
				.run_system_once(death_picker_pending)
				.map_err(|e| anyhow::anyhow!("{e}"))?
		);
		world
			.resource_mut::<WorldPlayerRespawnState>()
			.pending
			.as_mut()
			.unwrap()
			.first_life = true;
		assert!(
			!world
				.run_system_once(death_picker_pending)
				.map_err(|e| anyhow::anyhow!("{e}"))?
		);
		Ok(())
	}

	#[test]
	fn respawn_system_gate_is_pending_only() -> anyhow::Result<()> {
		let mut world = World::new();
		world.init_resource::<WorldPlayerRespawnState>();
		let pending = world
			.run_system_once(world_player_respawn_pending)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(!pending);
		Ok(())
	}

	#[test]
	fn orphaned_locked_map_closes_when_a_live_player_has_no_pending() -> anyhow::Result<()> {
		let mut world = World::new();
		world.init_resource::<WorldPlayerRespawnState>();
		world.insert_resource(WorldMapView { open: true, close_locked: true, ..default() });
		let orphaned = world
			.run_system_once(orphaned_locked_respawn_map)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(orphaned);
		let player = world.spawn(VegetationPlayer).id();
		mark_primary(&mut world, player);
		world
			.run_system_once(close_orphaned_locked_respawn_map)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(!world.resource::<WorldMapView>().open);
		assert!(!world.resource::<WorldMapView>().close_locked);
		assert!(world.resource::<WorldMapView>().begin_life);
		Ok(())
	}

	#[test]
	fn a_live_player_does_not_close_an_unlocked_map() -> anyhow::Result<()> {
		let mut world = respawn_world(0.0, true, true);
		let player = world.spawn(VegetationPlayer).id();
		mark_primary(&mut world, player);
		world.insert_resource(WorldMapView {
			open: true,
			focus: Vec2::new(3.0, 5.0),
			height: crate::map_view::DEFAULT_MAP_HEIGHT,
			close_locked: false,
			begin_life: false,
			owner: None,
		});
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(world.resource::<WorldMapView>().open);
		assert!(!world.resource::<WorldMapView>().close_locked);
		assert!(!world.resource::<WorldMapView>().begin_life);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_none());
		Ok(())
	}

	#[test]
	fn a_life_ending_respawn_stays_where_it_fell() -> anyhow::Result<()> {
		let mut world = respawn_world(0.0, true, true);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		release_pending_placement(&mut world)?;

		let ended: Vec<_> = world.resource_mut::<Messages<PlayerLifeEnded>>().drain().collect();
		assert_eq!(ended, vec![PlayerLifeEnded]);
		let mut bodies = world
			.query_filtered::<(&Transform, Has<WorldPlayerAppearanceRequested>), With<VegetationPlayer>>(
			);
		let (body, requested) = bodies.single(&world)?;
		assert_eq!(body.translation.xz(), Vec2::new(3.0, 5.0));
		assert!(!requested, "the next life's loadout dresses the body");
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_none());
		assert!(!world.resource::<WorldMapView>().open);
		assert!(world.resource::<WorldMapView>().begin_life);
		Ok(())
	}

	#[test]
	fn leaving_the_mode_mid_respawn_replaces_the_body_at_once() -> anyhow::Result<()> {
		let mut world = respawn_world(4.0, false, true);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(
			world.resource::<WorldPlayerRespawnState>().pending.is_some(),
			"a paused death in the same mode keeps waiting"
		);

		world.insert_resource(State::new(ActiveGenerationMode::of::<OtherMode>()));
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		release_pending_placement(&mut world)?;
		let ended: Vec<_> = world.resource_mut::<Messages<PlayerLifeEnded>>().drain().collect();
		assert!(ended.is_empty(), "leaving ends no life");
		let mut bodies = world.query_filtered::<(), With<VegetationPlayer>>();
		assert_eq!(bodies.iter(&world).count(), 1);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_none(), "glaze clears");
		assert!(!world.resource::<WorldMapView>().open);
		Ok(())
	}

	fn discovery_respawn_world(elapsed: f32) -> World {
		let mut world = respawn_world(4.0, true, true);
		world.insert_resource(WorldPlayerRespawnConfig { delay_secs: 4.0, ..default() });
		let mut state = world.resource_mut::<WorldPlayerRespawnState>();
		let pending = state.pending.as_mut().unwrap();
		pending.origin = RespawnOrigin::began(Some(std::any::TypeId::of::<EndsLife>()), false);
		pending.timer.set_elapsed(std::time::Duration::from_secs_f32(elapsed));
		world
	}

	#[test]
	fn discovery_respawn_waits_for_a_map_pick() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;

		assert!(world.resource::<WorldMapView>().open);
		assert!(world.resource::<WorldMapView>().close_locked);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		let mut bodies = world.query_filtered::<(), With<VegetationPlayer>>();
		assert_eq!(bodies.iter(&world).count(), 0);
		Ok(())
	}

	#[test]
	fn discovery_respawn_spawns_at_the_chosen_poi() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		let poi = world.spawn_empty().id();
		world.resource_mut::<PoiRegistry>().upsert(
			poi,
			poi_intelligence::Poi::new(PoiId(1), URBAN_POI).with_arrival_radius(8.0),
			Vec3::new(80.0, 4.0, 5.0),
			true,
			false,
		)?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		write_choice(&mut world, Some(PoiId(1)))?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(live_player_count(&mut world), 0);
		release_pending_placement(&mut world)?;

		let mut bodies =
			world.query_filtered::<(&Transform, Has<OffTerrainAnchor>), With<VegetationPlayer>>();
		let (body, anchored) = bodies.single(&world)?;
		assert_eq!(body.translation.xz(), Vec2::new(80.0, 5.0));
		assert!(!anchored, "urban pins stay outdoor");
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_none());
		assert!(!world.resource::<WorldMapView>().open);
		assert!(world.resource::<WorldMapView>().begin_life);
		Ok(())
	}

	#[test]
	fn delayed_terrain_support_keeps_the_arrival_pending() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		let poi = world.spawn_empty().id();
		world.resource_mut::<PoiRegistry>().upsert(
			poi,
			poi_intelligence::Poi::new(PoiId(1), URBAN_POI).with_arrival_radius(8.0),
			Vec3::new(80.0, 4.0, 5.0),
			true,
			false,
		)?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		write_choice(&mut world, Some(PoiId(1)))?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(live_player_count(&mut world), 0);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		let identity = world
			.resource::<WorldPlayerRespawnState>()
			.pending_identity()
			.ok_or_else(|| anyhow::anyhow!("pending identity"))?;
		assert!(world
			.resource::<maybraid_spawns_placement::PlacementWork>()
			.get(identity)
			.is_some_and(|pending| !pending.readiness.ready()));
		release_pending_placement(&mut world)?;
		assert_eq!(live_player_count(&mut world), 1);
		Ok(())
	}

	#[test]
	fn discovery_respawn_keeps_an_interior_poi_floor() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		let poi = world.spawn_empty().id();
		let floor = Vec3::new(80.0, 12.0, 5.0);
		world.resource_mut::<PoiRegistry>().upsert(
			poi,
			poi_intelligence::Poi::new(PoiId(1), LOCAL_POI)
				.with_floor_support()
				.with_arrival_radius(4.0),
			floor,
			true,
			false,
		)?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		write_choice(&mut world, Some(PoiId(1)))?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(live_player_count(&mut world), 0, "interior waits for its floor collider");
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		release_pending_placement(&mut world)?;

		let mut bodies = world.query_filtered::<
			(&Transform, Has<AwaitingTerrainSurface>, Has<OffTerrainAnchor>),
			With<VegetationPlayer>,
		>();
		let (body, awaiting, anchored) = bodies.single(&world)?;
		assert_eq!(
			body.translation,
			floor + Vec3::Y * characters::LocomotionCapsule::HUMANOID.spawn_height()
		);
		assert!(!awaiting, "construction is not held for a later terrain snap");
		assert!(!anchored, "interior no longer uses OffTerrainAnchor");
		Ok(())
	}

	#[test]
	fn arrival_support_controls_floor_policy_independent_of_kind() {
		let room = PoiRecord {
			id: PoiId(1),
			entity: Entity::from_bits(1),
			kind: LOCAL_POI,
			position: Vec3::new(8.0, 12.0, 3.0),
			arrival_radius: 4.0,
			support: poi_intelligence::PoiSupport::Floor,
			salience: 1.0,
			local: true,
			global: false,
		};
		let lounge = PoiRecord { kind: SALOON_POI, ..room };
		let urban =
			PoiRecord { kind: LOCAL_POI, support: poi_intelligence::PoiSupport::Terrain, ..room };
		let grove = PoiRecord {
			kind: VEGETATION_POI,
			local: false,
			global: true,
			support: poi_intelligence::PoiSupport::Terrain,
			..room
		};
		assert_eq!(
			maybraid_spawns_placement::PlacementPolicy::for_poi(&room),
			maybraid_spawns_placement::PlacementPolicy::InteriorFloor
		);
		assert_eq!(
			maybraid_spawns_placement::PlacementPolicy::for_poi(&lounge),
			maybraid_spawns_placement::PlacementPolicy::InteriorFloor
		);
		assert_eq!(
			maybraid_spawns_placement::PlacementPolicy::for_poi(&urban),
			maybraid_spawns_placement::PlacementPolicy::OutdoorGround
		);
		assert_eq!(
			maybraid_spawns_placement::PlacementPolicy::for_poi(&grove),
			maybraid_spawns_placement::PlacementPolicy::OutdoorGround
		);
	}

	#[test]
	fn discovery_respawn_waits_until_the_player_picks() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;

		assert!(world.resource::<WorldMapView>().open);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		let mut bodies = world.query_filtered::<(), With<VegetationPlayer>>();
		assert_eq!(bodies.iter(&world).count(), 0);
		Ok(())
	}

	#[test]
	fn a_new_life_forces_third_person() -> anyhow::Result<()> {
		use player_camera::CameraPov;

		let mut world = World::new();
		world.insert_resource(WorldMapView { begin_life: true, ..default() });
		world.spawn((
			FollowCamera::default(),
			CameraController {
				pov: CameraPov::Map,
				resume_pov: CameraPov::FirstPerson,
				..default()
			},
		));
		world
			.run_system_once(apply_camera_begin_life)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let controller = world.query::<&CameraController>().single(&world)?;
		assert_eq!(controller.pov, CameraPov::ThirdPerson);
		assert!(!world.resource::<WorldMapView>().begin_life);
		Ok(())
	}

	#[test]
	fn a_stick_flick_picks_the_next_closest_poi_in_that_direction() {
		let west = PoiId(1);
		let near_east = PoiId(2);
		let far_east = PoiId(3);
		let north = PoiId(4);
		let picked = nearest_in_direction(
			Vec2::ZERO,
			Some(west),
			Vec2::X,
			&[
				(west, Vec2::new(-10.0, 0.0)),
				(near_east, Vec2::new(20.0, 2.0)),
				(far_east, Vec2::new(80.0, 1.0)),
				(north, Vec2::new(4.0, 40.0)),
			],
		);
		assert_eq!(picked, Some(near_east));
	}

	#[test]
	fn a_stick_flick_can_reach_a_well_aimed_far_poi() {
		let here = PoiId(1);
		let beside = PoiId(2);
		let ahead = PoiId(3);
		let picked = nearest_in_direction(
			Vec2::ZERO,
			Some(here),
			Vec2::Y,
			&[(here, Vec2::ZERO), (beside, Vec2::new(20.0, 8.0)), (ahead, Vec2::new(4.0, 90.0))],
		);
		assert_eq!(picked, Some(ahead));
	}

	fn consume_stick_flick(resting: &mut bool, stick: Vec2) -> Option<Vec2> {
		const STICK_REST: f32 = 0.28;
		const STICK_FLICK: f32 = 0.45;
		let mag = stick.length();
		if mag < STICK_REST {
			*resting = true;
			return None;
		}
		if *resting && mag >= STICK_FLICK {
			*resting = false;
			Some(stick)
		} else {
			None
		}
	}

	#[test]
	fn a_stick_flick_waits_for_the_stick_to_come_home() {
		let mut resting = true;
		assert_eq!(consume_stick_flick(&mut resting, Vec2::X), Some(Vec2::X));
		assert!(!resting);
		assert_eq!(consume_stick_flick(&mut resting, Vec2::X), None);
		assert_eq!(consume_stick_flick(&mut resting, Vec2::ZERO), None);
		assert!(resting);
		assert_eq!(consume_stick_flick(&mut resting, Vec2::NEG_X), Some(Vec2::NEG_X));
	}

	fn write_choice(world: &mut World, poi: Option<PoiId>) -> anyhow::Result<()> {
		let identity = world
			.resource::<WorldPlayerRespawnState>()
			.pending_identity()
			.ok_or_else(|| anyhow::anyhow!("pending identity"))?;
		world.write_message(PlayerChoseRespawnPoi::new(identity, poi));
		Ok(())
	}

	#[derive(Resource, Default)]
	struct PickerTestSequence(u64);

	fn arm_locked_picker_input(world: &mut World) -> anyhow::Result<()> {
		use maybraid_controllers_core::{
			CaptureKind, InputRouter, InputSource, ScopeOwner, UiTarget,
		};
		world.init_resource::<InputRouter>();
		world.init_resource::<Messages<maybraid_controllers_core::RoutingEvent>>();
		world.init_resource::<SpawnPickerSheet>();
		world.init_resource::<Messages<maybraid_spawns_player::DestinationSelected>>();
		world.init_resource::<PickerTestSequence>();
		let source = if let Some(primary) = world.get_resource::<PrimaryVirtualPad>() {
			primary.0
		} else {
			let source = world.spawn_empty().id();
			world.insert_resource(PrimaryVirtualPad(source));
			source
		};
		world
			.entity_mut(source)
			.insert(VirtualPadController::new(PadDevices::keyboard_mouse()));
		world.resource_mut::<InputRouter>().set_local_source(source);
		let map_root = world.spawn(crate::map_view::MapNameHud).id();
		world.resource_mut::<InputRouter>().acquire_capture(
			InputSource::virtual_pad(source),
			ScopeOwner::ui(UiTarget::new(map_root)),
			CaptureKind::Overlay,
		);
		world.add_observer(maybraid_spawns_player::dispatch_spawn_picker);
		world
			.run_system_once(crate::spawn_picker::sync_spawn_picker_sheet)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		world
			.run_system_once(crate::spawn_picker::refresh_spawn_picker_focus)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		world.flush();
		world
			.run_system_once(crate::spawn_picker::refresh_spawn_picker_focus)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(world.resource::<InputRouter>().blocks_actor(InputSource::virtual_pad(source)));
		Ok(())
	}

	fn send_picker_pad(world: &mut World, pad: VirtualPad) -> anyhow::Result<()> {
		use maybraid_controllers_core::{InputRouter, InputSource, UiPadEvent};
		let source = world.resource::<PrimaryVirtualPad>().0;
		let sequence = {
			let mut sequence = world.resource_mut::<PickerTestSequence>();
			sequence.0 += 1;
			sequence.0
		};
		let input = world
			.resource::<InputRouter>()
			.route_ui(
				InputSource::virtual_pad(source),
				VirtualPadEvent {
					source,
					sequence,
					delta: std::time::Duration::from_millis(16),
					pad,
				},
			)
			.ok_or_else(|| anyhow::anyhow!("picker UI route"))?;
		let entity = input.target().ui_entity().ok_or_else(|| anyhow::anyhow!("UI target"))?;
		world.trigger(UiPadEvent { entity, input });
		world.flush();
		Ok(())
	}

	fn press_a_on_pad(world: &mut World) -> anyhow::Result<()> {
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.hold_digital(PadButton::A);
		pad.finish_digital();
		send_picker_pad(world, pad)
	}

	fn confirm_picker_from_a(world: &mut World) -> anyhow::Result<()> {
		press_a_on_pad(world)?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		Ok(())
	}

	fn complete_constructed_arrival(world: &mut World) -> anyhow::Result<()> {
		world
			.run_system_once(maybraid_spawns_actors::realize_actors)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		world
			.run_system_once(request_world_appearance)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		world
			.run_system_once(maybraid_spawns_player::complete_player_handoffs)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		world
			.run_system_once(apply_player_activation)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		Ok(())
	}

	fn current_attempt(world: &World) -> anyhow::Result<maybraid_spawns_player::PlacementAttempt> {
		world
			.resource::<WorldPlayerRespawnState>()
			.pending_attempt()
			.ok_or_else(|| anyhow::anyhow!("pending attempt"))
	}

	fn write_placement_ready(
		world: &mut World,
		identity: maybraid_spawns_player::SpawnIdentity,
		at: Vec3,
	) {
		let attempt = world
			.resource::<WorldPlayerRespawnState>()
			.pending_attempt()
			.unwrap_or_default();
		world.write_message(maybraid_spawns_placement::PlacementReady::new(
			identity,
			attempt,
			at,
			maybraid_spawns_placement::PlacementPolicy::OutdoorGround,
			true,
		));
	}

	fn release_pending_placement(world: &mut World) -> anyhow::Result<()> {
		world
			.resource_mut::<Messages<maybraid_spawns_placement::PlacementFailed>>()
			.clear();
		let identity = world
			.resource::<WorldPlayerRespawnState>()
			.pending_identity()
			.ok_or_else(|| anyhow::anyhow!("pending identity"))?;
		let attempt = current_attempt(world)?;
		let (position, policy) = world
			.resource::<maybraid_spawns_placement::PlacementWork>()
			.get(identity)
			.map(|pending| {
				let position = pending
					.accepted
					.map(|pose| pose.position)
					.unwrap_or_else(|| pending.search.standing_at(pending.search.hint_surface_y()));
				(position, pending.policy)
			})
			.ok_or_else(|| anyhow::anyhow!("pending search"))?;
		world.write_message(maybraid_spawns_placement::PlacementReady::new(
			identity, attempt, position, policy, true,
		));
		world
			.run_system_once(apply_placement_outcomes)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		complete_constructed_arrival(world)?;
		world
			.run_system_once(cancel_orphaned_placement)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		Ok(())
	}

	fn confirm_and_place(world: &mut World) -> anyhow::Result<()> {
		confirm_picker_from_a(world)?;
		release_pending_placement(world)
	}

	fn live_player_count(world: &mut World) -> usize {
		world.query_filtered::<(), With<VegetationPlayer>>().iter(world).count()
	}

	#[test]
	fn a_stick_flick_moves_the_picker_highlight() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		let west = world.spawn_empty().id();
		let east = world.spawn_empty().id();
		world.resource_mut::<PoiRegistry>().upsert(
			west,
			poi_intelligence::Poi::new(PoiId(1), URBAN_POI).with_arrival_radius(8.0),
			Vec3::new(-30.0, 4.0, 5.0),
			true,
			false,
		)?;
		world.resource_mut::<PoiRegistry>().upsert(
			east,
			poi_intelligence::Poi::new(PoiId(2), URBAN_POI).with_arrival_radius(8.0),
			Vec3::new(40.0, 4.0, 5.0),
			true,
			false,
		)?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		{
			let mut state = world.resource_mut::<WorldPlayerRespawnState>();
			let pending = state.pending.as_mut().unwrap();
			pending.candidates = vec![PoiId(1), PoiId(2)];
			pending.highlighted = Some(PoiId(1));
			pending.highlighted_at = Some(Vec2::new(-30.0, 5.0));
			pending.stick_resting = true;
		}
		world.insert_resource(WorldMapView {
			open: true,
			focus: Vec2::new(3.0, 5.0),
			height: crate::map_view::DEFAULT_MAP_HEIGHT,
			close_locked: true,
			begin_life: false,
			owner: None,
		});
		arm_locked_picker_input(&mut world)?;
		let mut pad = VirtualPad::default();
		pad.begin_frame();
		pad.add_move(Vec2::NEG_X);
		pad.finish_digital();
		assert!(!pad.just_pressed(PadButton::DpadLeft));
		send_picker_pad(&mut world, pad)?;
		let pending = world.resource::<WorldPlayerRespawnState>().pending.as_ref().unwrap();
		assert_eq!(pending.highlighted, Some(PoiId(2)));
		assert_eq!(pending.highlighted_at, Some(Vec2::new(40.0, 5.0)));
		assert_eq!(
			world.resource::<WorldMapView>().focus,
			Vec2::new(3.0, 5.0),
			"the view stays on the death point; flicks do not recenter"
		);
		Ok(())
	}

	#[test]
	fn first_spawn_a_creates_the_player_without_an_actor() -> anyhow::Result<()> {
		let mut world = respawn_world(0.0, true, true);
		{
			let mut state = world.resource_mut::<WorldPlayerRespawnState>();
			let pending = state.pending.as_mut().unwrap();
			pending.origin = RespawnOrigin::began(Some(std::any::TypeId::of::<EndsLife>()), false);
			pending.first_life = true;
			pending.timer = Timer::from_seconds(0.0, TimerMode::Once);
		}
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(live_player_count(&mut world), 0);
		assert!(world.resource::<WorldMapView>().close_locked);
		arm_locked_picker_input(&mut world)?;
		confirm_picker_from_a(&mut world)?;
		assert_eq!(live_player_count(&mut world), 0);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		release_pending_placement(&mut world)?;
		assert_eq!(live_player_count(&mut world), 1);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_none());
		assert!(world.resource::<WorldMapView>().begin_life);
		Ok(())
	}

	#[test]
	fn death_respawn_a_creates_the_player_without_an_actor() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(live_player_count(&mut world), 0);
		assert!(world.resource::<WorldMapView>().close_locked);
		arm_locked_picker_input(&mut world)?;
		confirm_and_place(&mut world)?;
		assert_eq!(live_player_count(&mut world), 1);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_none());
		assert!(world.resource::<WorldMapView>().begin_life);
		Ok(())
	}

	#[test]
	fn first_spawn_a_records_persistent_placement_work() -> anyhow::Result<()> {
		let mut world = respawn_world(0.0, true, true);
		{
			let mut state = world.resource_mut::<WorldPlayerRespawnState>();
			let pending = state.pending.as_mut().unwrap();
			pending.origin = RespawnOrigin::began(Some(std::any::TypeId::of::<EndsLife>()), false);
			pending.first_life = true;
			pending.timer = Timer::from_seconds(0.0, TimerMode::Once);
		}
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let identity = world
			.resource::<WorldPlayerRespawnState>()
			.pending_identity()
			.ok_or_else(|| anyhow::anyhow!("pending identity"))?;
		arm_locked_picker_input(&mut world)?;
		confirm_picker_from_a(&mut world)?;
		let work = world.resource::<maybraid_spawns_placement::PlacementWork>();
		assert!(
			work.get(identity).is_some(),
			"placement must survive the confirm frame, not a one-shot message"
		);
		assert_eq!(live_player_count(&mut world), 0);
		release_pending_placement(&mut world)?;
		assert_eq!(live_player_count(&mut world), 1);
		assert!(world.resource::<maybraid_spawns_placement::PlacementWork>().is_empty());
		Ok(())
	}

	#[test]
	fn first_spawn_activates_exactly_once() -> anyhow::Result<()> {
		let mut world = respawn_world(0.0, true, true);
		{
			let mut state = world.resource_mut::<WorldPlayerRespawnState>();
			let pending = state.pending.as_mut().unwrap();
			pending.origin = RespawnOrigin::began(Some(std::any::TypeId::of::<EndsLife>()), false);
			pending.first_life = true;
			pending.timer = Timer::from_seconds(0.0, TimerMode::Once);
		}
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let identity = world
			.resource::<WorldPlayerRespawnState>()
			.pending_identity()
			.ok_or_else(|| anyhow::anyhow!("pending identity"))?;
		arm_locked_picker_input(&mut world)?;
		confirm_and_place(&mut world)?;
		assert_eq!(live_player_count(&mut world), 1);
		assert_eq!(world.resource::<WorldPlayerRespawnState>().last_activated(), Some(identity));
		write_placement_ready(&mut world, identity, Vec3::ZERO);
		world
			.run_system_once(apply_placement_outcomes)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(live_player_count(&mut world), 1);
		assert_eq!(world.resource::<WorldPlayerRespawnState>().last_activated(), Some(identity));
		Ok(())
	}

	#[test]
	fn registered_handoff_applies_motor_camera_and_picker_once() -> anyhow::Result<()> {
		use avian3d::prelude::{Collider, PhysicsPlugins, RigidBody};
		use characters::LocomotionCapsule;
		use lod_avian::PhysicsInteractionLayer;
		use maybraid_spawns_placement::{PendingPlacement, PlacementSearch, PlacementWork};
		use maybraid_spawns_player::ArrivalDestination;
		use player::{Player as MotorPlayer, PlayerLook};
		use player_camera::CameraPov;

		let mut app = App::new();
		app.add_plugins((
			MinimalPlugins,
			TransformPlugin,
			PhysicsPlugins::default(),
			bevy::asset::AssetPlugin::default(),
			bevy::mesh::MeshPlugin,
		));
		maybraid_spawns_player::register_player_spawn_runtime(&mut app);
		maybraid_spawns_placement::register_placement_runtime(&mut app);
		maybraid_spawns_placement::register_placement_physics(&mut app);
		maybraid_spawns_actors::register_actor_spawn_runtime(&mut app);
		app.insert_resource(WorldGameplayEnabled(true));
		app.init_resource::<WorldMapView>();
		app.init_resource::<CharacterLocomotion>();
		app.init_resource::<Assets<StandardMaterial>>();
		app.init_resource::<PoiRegistry>();
		app.init_resource::<HcsgStorage>();
		app.init_resource::<TerrainCellLayout>();
		app.insert_resource(WorldBaseTerrain(durham::BaseTerrainNoise::from_config(
			&durham::TerrainConfig::new(42),
		)));
		app.init_resource::<Messages<PlayerChoseRespawnPoi>>();
		app.init_resource::<Messages<PlayerLifeEnded>>();
		app.insert_resource(State::new(ActiveGenerationMode::of::<EndsLife>()));
		app.configure_sets(
			Update,
			(
				maybraid_spawns_placement::PlacementSystems::Poll,
				maybraid_spawns_actors::ActorSpawnSystems::Realize,
				PlayerHandoffSystems::Activate,
			)
				.chain(),
		);
		app.add_systems(
			Update,
			(
				apply_placement_outcomes
					.after(maybraid_spawns_placement::PlacementSystems::Poll)
					.before(maybraid_spawns_actors::ActorSpawnSystems::Realize),
				request_world_appearance.after(maybraid_spawns_actors::ActorSpawnSystems::Realize),
				apply_player_activation.after(PlayerHandoffSystems::Activate),
				apply_camera_begin_life.after(apply_player_activation),
			),
		);
		app.finish();

		app.world_mut().spawn((
			Transform::from_xyz(0.0, 0.0, 0.0),
			RigidBody::Static,
			Collider::cuboid(20.0, 0.2, 20.0),
			PhysicsInteractionLayer::fixed_layers(),
		));
		app.world_mut().spawn((
			FollowCamera::default(),
			CameraController { pov: CameraPov::Map, ..default() },
		));
		app.world_mut().insert_resource(WorldMapView {
			open: true,
			close_locked: true,
			begin_life: false,
			..default()
		});
		let identity = app.world_mut().resource_mut::<WorldPlayerRespawnState>().begin_arrival(
			ArrivalReason::FirstSpawn { at: Vec3::ZERO },
			RespawnOrigin::began(Some(std::any::TypeId::of::<EndsLife>()), false),
			0.0,
		);
		let attempt = {
			let mut state = app.world_mut().resource_mut::<WorldPlayerRespawnState>();
			if let Some(pending) = state.pending.as_mut() {
				pending.first_life = true;
			}
			state.begin_placement(identity).expect("attempt")
		};
		app.world_mut().resource_mut::<PlacementWork>().insert(PendingPlacement::new(
			identity,
			attempt,
			ArrivalDestination::Fallback,
			PlacementSearch::outdoor_hint(Vec2::ZERO, 0.0, LocomotionCapsule::HUMANOID),
		));
		app.update();
		app.update();
		app.update();

		{
			let world = app.world_mut();
			assert_eq!(live_player_count(world), 1);
			assert!(world.resource::<WorldPlayerRespawnState>().pending.is_none());
			assert_eq!(
				world.resource::<WorldPlayerRespawnState>().last_activated(),
				Some(identity)
			);
			assert!(!world.resource::<WorldMapView>().open);
			let actor = world.query_filtered::<Entity, With<VegetationPlayer>>().single(&*world)?;
			assert!(world.get::<MotorPlayer>(actor).is_some());
			assert!(world.get::<PlayerLook>(actor).is_some());
			let controller = world.query::<&CameraController>().single(&*world)?;
			assert_eq!(controller.pov, CameraPov::ThirdPerson);
		}
		app.world_mut().write_message(maybraid_spawns_placement::PlacementReady::new(
			identity,
			attempt,
			Vec3::ZERO,
			maybraid_spawns_placement::PlacementPolicy::OutdoorGround,
			true,
		));
		app.update();
		assert_eq!(live_player_count(app.world_mut()), 1);
		Ok(())
	}

	#[test]
	fn first_physics_steps_beside_a_wall_do_not_shove_laterally() -> anyhow::Result<()> {
		use avian3d::prelude::{Collider, PhysicsPlugins, RigidBody};
		use characters::LocomotionCapsule;
		use lod_avian::PhysicsInteractionLayer;
		use maybraid_spawns_placement::{PendingPlacement, PlacementSearch, PlacementWork};
		use maybraid_spawns_player::ArrivalDestination;

		let mut app = App::new();
		app.add_plugins((
			MinimalPlugins,
			TransformPlugin,
			PhysicsPlugins::default(),
			bevy::asset::AssetPlugin::default(),
			bevy::mesh::MeshPlugin,
		));
		maybraid_spawns_player::register_player_spawn_runtime(&mut app);
		maybraid_spawns_placement::register_placement_runtime(&mut app);
		maybraid_spawns_placement::register_placement_physics(&mut app);
		maybraid_spawns_actors::register_actor_spawn_runtime(&mut app);
		app.insert_resource(WorldGameplayEnabled(true));
		app.init_resource::<WorldMapView>();
		app.init_resource::<CharacterLocomotion>();
		app.init_resource::<Assets<StandardMaterial>>();
		app.init_resource::<PoiRegistry>();
		app.init_resource::<HcsgStorage>();
		app.init_resource::<TerrainCellLayout>();
		app.insert_resource(WorldBaseTerrain(durham::BaseTerrainNoise::from_config(
			&durham::TerrainConfig::new(42),
		)));
		app.init_resource::<Messages<PlayerChoseRespawnPoi>>();
		app.init_resource::<Messages<PlayerLifeEnded>>();
		app.configure_sets(
			Update,
			(
				maybraid_spawns_placement::PlacementSystems::Poll,
				maybraid_spawns_actors::ActorSpawnSystems::Realize,
				PlayerHandoffSystems::Activate,
			)
				.chain(),
		);
		app.add_systems(
			Update,
			(
				apply_placement_outcomes
					.after(maybraid_spawns_placement::PlacementSystems::Poll)
					.before(maybraid_spawns_actors::ActorSpawnSystems::Realize),
				apply_player_activation.after(PlayerHandoffSystems::Activate),
			),
		);
		app.finish();

		app.world_mut().spawn((
			Transform::from_xyz(0.0, 0.0, 0.0),
			RigidBody::Static,
			Collider::cuboid(20.0, 0.2, 20.0),
			PhysicsInteractionLayer::fixed_layers(),
		));
		app.world_mut().spawn((
			Transform::from_xyz(1.1, 1.2, 0.0),
			RigidBody::Static,
			Collider::cuboid(0.3, 1.2, 4.0),
			PhysicsInteractionLayer::fixed_layers(),
		));
		let identity = app.world_mut().resource_mut::<WorldPlayerRespawnState>().begin_arrival(
			ArrivalReason::FirstSpawn { at: Vec3::ZERO },
			RespawnOrigin::began(None, false),
			0.0,
		);
		let attempt = app
			.world_mut()
			.resource_mut::<WorldPlayerRespawnState>()
			.begin_placement(identity)
			.expect("attempt");
		app.world_mut().resource_mut::<PlacementWork>().insert(PendingPlacement::new(
			identity,
			attempt,
			ArrivalDestination::Fallback,
			PlacementSearch::outdoor_hint(Vec2::ZERO, 0.0, LocomotionCapsule::HUMANOID),
		));
		for _ in 0..3 {
			app.update();
		}
		let start = {
			let world = app.world_mut();
			let actor = world.query_filtered::<Entity, With<VegetationPlayer>>().single(&*world)?;
			world.get::<Transform>(actor).expect("pose").translation
		};
		assert!(start.xz().length() < 0.05, "accepted pose stays on the column: {start}");
		for _ in 0..8 {
			app.update();
		}
		let later = {
			let world = app.world_mut();
			let actor = world.query_filtered::<Entity, With<VegetationPlayer>>().single(&*world)?;
			world.get::<Transform>(actor).expect("pose").translation
		};
		assert!(
			(later.xz() - start.xz()).length() < 0.25,
			"first physics steps must not shove off the column: start={start} later={later}"
		);
		Ok(())
	}

	#[test]
	fn placement_failure_preserves_the_arrival_and_is_retryable() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		write_choice(&mut world, None)?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let identity = world
			.resource::<WorldPlayerRespawnState>()
			.pending_identity()
			.ok_or_else(|| anyhow::anyhow!("pending identity"))?;
		world.write_message(maybraid_spawns_placement::PlacementFailed::new(
			identity,
			current_attempt(&world)?,
			maybraid_spawns_player::SpawnFailureReason::Clearance,
		));
		world
			.run_system_once(apply_placement_outcomes)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(live_player_count(&mut world), 0);
		assert!(world
			.resource::<WorldPlayerRespawnState>()
			.pending
			.as_ref()
			.is_some_and(|pending| pending.phase.is_choosing() && pending.placement_failed()));
		world
			.resource_mut::<Messages<maybraid_spawns_placement::PlacementFailed>>()
			.clear();
		assert!(world.resource_mut::<WorldPlayerRespawnState>().await_support(identity));
		release_pending_placement(&mut world)?;
		assert_eq!(live_player_count(&mut world), 1);
		Ok(())
	}

	#[test]
	fn cancel_during_loading_drops_a_later_ready() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		write_choice(&mut world, None)?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let identity = world
			.resource::<WorldPlayerRespawnState>()
			.pending_identity()
			.ok_or_else(|| anyhow::anyhow!("pending identity"))?;
		assert!(world
			.resource_mut::<maybraid_spawns_placement::PlacementWork>()
			.cancel(identity)
			.is_some());
		if let Some(pending) = world.resource_mut::<WorldPlayerRespawnState>().pending.as_mut() {
			pending.advance(maybraid_spawns_player::ArrivalPhase::ChoosingDestination);
		}
		write_placement_ready(&mut world, identity, Vec3::Y);
		world
			.run_system_once(apply_placement_outcomes)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(live_player_count(&mut world), 0);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		Ok(())
	}

	#[test]
	fn session_exit_cancels_pending_placement() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		write_choice(&mut world, None)?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let stale = world
			.resource::<WorldPlayerRespawnState>()
			.pending_identity()
			.ok_or_else(|| anyhow::anyhow!("pending identity"))?;
		world
			.run_system_once(reset_first_spawn_offer)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		world
			.run_system_once(cancel_orphaned_placement)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(world.resource::<maybraid_spawns_placement::PlacementWork>().is_empty());
		write_placement_ready(&mut world, stale, Vec3::Y);
		world
			.run_system_once(apply_placement_outcomes)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(live_player_count(&mut world), 0);
		Ok(())
	}

	#[test]
	fn a_stale_placement_ready_does_not_activate() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let stale = world
			.resource::<WorldPlayerRespawnState>()
			.pending_identity()
			.ok_or_else(|| anyhow::anyhow!("pending identity"))?;
		world
			.run_system_once(reset_first_spawn_offer)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		world.resource_mut::<WorldPlayerRespawnState>().begin_arrival(
			ArrivalReason::Death { at: Vec3::new(3.0, 4.0, 5.0) },
			RespawnOrigin::began(None, false),
			0.0,
		);
		write_placement_ready(&mut world, stale, Vec3::Y);
		world
			.run_system_once(apply_placement_outcomes)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(live_player_count(&mut world), 0);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		Ok(())
	}

	#[test]
	fn a_stale_actor_spawned_does_not_activate() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let stale = world
			.resource::<WorldPlayerRespawnState>()
			.pending_identity()
			.ok_or_else(|| anyhow::anyhow!("pending identity"))?;
		world
			.run_system_once(reset_first_spawn_offer)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		world.resource_mut::<WorldPlayerRespawnState>().begin_arrival(
			ArrivalReason::Death { at: Vec3::new(3.0, 4.0, 5.0) },
			RespawnOrigin::began(None, false),
			0.0,
		);
		assert!(ActivatePlayerArrival::from_constructed(
			stale,
			maybraid_spawns_player::PlacementAttempt::new(1),
			Entity::from_bits(9),
			&mut world.resource_mut::<WorldPlayerRespawnState>(),
		)
		.is_none());
		assert_eq!(live_player_count(&mut world), 0);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		Ok(())
	}

	#[test]
	fn a_higher_priority_modal_blocks_picker_a() -> anyhow::Result<()> {
		use maybraid_controllers_core::{
			CaptureKind, InputRouter, InputSource, ScopeOwner, UiTarget,
		};

		let mut world = discovery_respawn_world(0.2);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		arm_locked_picker_input(&mut world)?;
		world
			.run_system_once(crate::spawn_picker::refresh_spawn_picker_focus)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		world.resource_mut::<InputRouter>().acquire_capture(
			InputSource::local_pad(),
			ScopeOwner::ui(UiTarget::new(Entity::from_bits(11))),
			CaptureKind::Overlay,
		);
		press_a_on_pad(&mut world)?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(live_player_count(&mut world), 0);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		assert!(world.resource::<WorldMapView>().open);
		assert!(world.resource::<WorldMapView>().close_locked);
		Ok(())
	}

	#[test]
	fn map_flicks_treat_stick_right_as_screen_right() {
		assert_eq!(map_flick_dir(Vec2::X), Vec2::NEG_X);
		assert_eq!(map_flick_dir(Vec2::Y), Vec2::Y);
	}

	struct PicksFirst;
	struct NoFirstPick;

	impl GenerationMode for PicksFirst {}
	impl GenerationMode for NoFirstPick {}

	fn first_spawn_world(pick: bool, spawn: Option<Vec2>) -> World {
		let mut world = World::new();
		world.init_resource::<WorldPlayerRespawnState>();
		world.init_resource::<WorldMapView>();
		world.insert_resource(WorldGameplayEnabled(true));
		world.insert_resource(PlayerSpawnXz(spawn));
		let mut policies = ModePlayerPolicies::default();
		if pick {
			policies.register(
				std::any::TypeId::of::<PicksFirst>(),
				world_player::ModePlayerPolicy {
					home: Vec2::ZERO,
					keep_waypoints: true,
					respawn_ends_life: false,
					pick_first_spawn: true,
				},
			);
			world.insert_resource(State::new(ActiveGenerationMode::of::<PicksFirst>()));
		} else {
			policies.register(
				std::any::TypeId::of::<NoFirstPick>(),
				world_player::ModePlayerPolicy {
					home: Vec2::ZERO,
					keep_waypoints: false,
					respawn_ends_life: true,
					pick_first_spawn: false,
				},
			);
			world.insert_resource(State::new(ActiveGenerationMode::of::<NoFirstPick>()));
		}
		world.insert_resource(policies);
		world
	}

	#[test]
	fn first_spawn_picker_retires_the_startup_body() -> anyhow::Result<()> {
		let mut world = first_spawn_world(true, None);
		let player = world.spawn((VegetationPlayer, Transform::from_xyz(12.0, 4.0, -8.0))).id();
		mark_primary(&mut world, player);
		world
			.run_system_once(queue_first_spawn_picker)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(!world.entities().contains(player));
		let state = world.resource::<WorldPlayerRespawnState>();
		let pending = state.pending.as_ref().expect("first life pending");
		assert!(pending.first_life);
		assert_eq!(pending.death_at.xz(), Vec2::new(12.0, -8.0));
		assert!(state.first_spawn_offered);
		Ok(())
	}

	#[test]
	fn first_spawn_picker_skips_an_explicit_start_at() -> anyhow::Result<()> {
		let mut world = first_spawn_world(true, Some(Vec2::new(-1500.0, -600.0)));
		let player = world.spawn((VegetationPlayer, Transform::from_xyz(12.0, 4.0, -8.0))).id();
		mark_primary(&mut world, player);
		world
			.run_system_once(queue_first_spawn_picker)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(world.entities().contains(player));
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_none());
		assert!(world.resource::<WorldPlayerRespawnState>().first_spawn_offered);
		Ok(())
	}

	#[test]
	fn recovery_skips_the_picker_with_a_saved_trail_before_first_wave() -> anyhow::Result<()> {
		let mut world = first_spawn_world(true, None);
		world.insert_resource(PlayerArrivalIntent::ResumeSaved);
		world.insert_resource(FirstWave { undiscovered: 1, remaining: 40, passed: false });
		world.insert_resource(TerrainCellLayout::default());
		world.insert_resource(WorldBaseTerrain(durham::BaseTerrainNoise::from_config(
			&durham::TerrainConfig::new(42),
		)));
		world.insert_resource(PlayerPositionWaypoints {
			positions: vec![Vec3::new(2178.3, 36.6, 1383.6)],
			just_loaded: false,
			resume_pending: false,
			..default()
		});
		let player =
			world.spawn((VegetationPlayer, Transform::from_xyz(2178.3, 36.6, 1383.6))).id();
		mark_primary(&mut world, player);
		world
			.run_system_once(queue_first_spawn_picker)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(world.entities().contains(player));
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_none());
		assert!(world.resource::<WorldPlayerRespawnState>().first_spawn_offered);
		Ok(())
	}

	#[test]
	fn manual_entry_offers_the_picker_at_the_saved_trail_on_every_session() -> anyhow::Result<()> {
		let mut world = first_spawn_world(true, None);
		world.insert_resource(PlayerArrivalIntent::Choose);
		world.insert_resource(TerrainCellLayout::default());
		world.insert_resource(WorldBaseTerrain(durham::BaseTerrainNoise::from_config(
			&durham::TerrainConfig::new(42),
		)));
		let saved = Vec3::new(1712.9, -351.0, 935.1);
		world.insert_resource(PlayerPositionWaypoints { positions: vec![saved], ..default() });
		let mut previous = None;
		for _ in 0..2 {
			world
				.run_system_once(reset_first_spawn_offer)
				.map_err(|error| anyhow::anyhow!("{error:?}"))?;
			let player = world.spawn((VegetationPlayer, Transform::from_translation(saved))).id();
			mark_primary(&mut world, player);
			world
				.run_system_once(queue_first_spawn_picker)
				.map_err(|error| anyhow::anyhow!("{error:?}"))?;
			assert!(!world.entities().contains(player));
			let state = world.resource::<WorldPlayerRespawnState>();
			let pending = state
				.pending
				.as_ref()
				.ok_or_else(|| anyhow::anyhow!("first spawn missing for manual entry"))?;
			assert_eq!(pending.reason, ArrivalReason::FirstSpawn { at: saved });
			assert_ne!(Some(pending.identity()), previous);
			previous = Some(pending.identity());
			assert_eq!(world.resource::<PlayerPositionWaypoints>().positions, vec![saved]);
		}
		Ok(())
	}

	#[test]
	fn recovery_without_a_saved_trail_offers_the_picker() -> anyhow::Result<()> {
		let mut world = first_spawn_world(true, None);
		world.insert_resource(PlayerArrivalIntent::ResumeSaved);
		let player = world.spawn((VegetationPlayer, Transform::from_xyz(-49.7, 78.3, 50.0))).id();
		mark_primary(&mut world, player);
		world
			.run_system_once(queue_first_spawn_picker)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(!world.entities().contains(player));
		assert!(world
			.resource::<WorldPlayerRespawnState>()
			.pending
			.as_ref()
			.is_some_and(|pending| pending.first_life));
		Ok(())
	}

	#[test]
	fn first_spawn_picker_skips_a_mode_that_does_not_pick() -> anyhow::Result<()> {
		let mut world = first_spawn_world(false, None);
		let player = world.spawn((VegetationPlayer, Transform::from_xyz(12.0, 4.0, -8.0))).id();
		mark_primary(&mut world, player);
		world
			.run_system_once(queue_first_spawn_picker)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(world.entities().contains(player));
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_none());
		assert!(!world.resource::<WorldPlayerRespawnState>().first_spawn_offered);
		Ok(())
	}

	#[test]
	fn first_spawn_picker_waits_for_near_hcsg() -> anyhow::Result<()> {
		let mut world = first_spawn_world(true, None);
		let storage = HcsgStorage::default();
		let demand = HcsgDemand::default();
		world.insert_resource(demand.clone());
		let player = world.spawn((VegetationPlayer, Transform::from_xyz(12.0, 4.0, -8.0))).id();
		mark_primary(&mut world, player);
		let region = Aabb3d::from_min_max(Vec3::ZERO, Vec3::new(8.0, 1.0, 1.0));
		demand.subscribe::<UnitXTile>(None, vec![region], None, HcsgClass::Near);

		world
			.run_system_once(queue_first_spawn_picker)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(
			world.entities().contains(player),
			"picker must not open while near HCSG work remains"
		);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_none());

		let _worker = spawn_worker(storage, demand.clone())?;
		anyhow::ensure!(demand.wait_idle(std::time::Duration::from_secs(10)));
		world
			.run_system_once(queue_first_spawn_picker)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(!world.entities().contains(player), "picker opens once near work drains");
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		Ok(())
	}

	#[test]
	fn first_spawn_picker_opens_once_first_wave_has_passed() -> anyhow::Result<()> {
		let mut world = first_spawn_world(true, None);
		let demand = HcsgDemand::default();
		world.insert_resource(demand.clone());
		let region = Aabb3d::from_min_max(Vec3::ZERO, Vec3::new(8.0, 1.0, 1.0));
		demand.subscribe::<UnitXTile>(None, vec![region], None, HcsgClass::Near);
		world.insert_resource(FirstWave { undiscovered: 1, remaining: 40, passed: true });
		let player = world.spawn((VegetationPlayer, Transform::from_xyz(12.0, 4.0, -8.0))).id();
		mark_primary(&mut world, player);
		world
			.run_system_once(queue_first_spawn_picker)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(!world.entities().contains(player), "unveil timeout must not pin the picker");
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		Ok(())
	}

	#[test]
	fn first_life_opens_the_map_immediately() -> anyhow::Result<()> {
		let mut world = respawn_world(4.0, true, true);
		{
			let mut state = world.resource_mut::<WorldPlayerRespawnState>();
			let pending = state.pending.as_mut().unwrap();
			pending.origin = RespawnOrigin::began(Some(std::any::TypeId::of::<EndsLife>()), false);
			pending.first_life = true;
			pending.timer = Timer::from_seconds(0.0, TimerMode::Once);
		}
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(world.resource::<WorldMapView>().open);
		assert!(world.resource::<WorldMapView>().close_locked);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		Ok(())
	}

	#[test]
	fn a_live_player_does_not_cancel_a_first_life_pending() -> anyhow::Result<()> {
		let mut world = respawn_world(0.0, true, true);
		{
			let mut state = world.resource_mut::<WorldPlayerRespawnState>();
			let pending = state.pending.as_mut().unwrap();
			pending.origin = RespawnOrigin::began(Some(std::any::TypeId::of::<EndsLife>()), false);
			pending.first_life = true;
		}
		let player = world.spawn(VegetationPlayer).id();
		mark_primary(&mut world, player);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		assert!(world.resource::<WorldMapView>().open);
		assert!(world.resource::<WorldMapView>().close_locked);
		Ok(())
	}

	#[test]
	fn first_life_does_not_paint_death_glaze() -> anyhow::Result<()> {
		let mut world = World::new();
		world.insert_resource(WorldPlayerRespawnState::with_pending(PendingPlayerRespawn::test(
			Vec3::ZERO,
			true,
		)));
		world.insert_resource(WorldGameplayEnabled(true));
		world.insert_resource(WorldMapView { open: true, close_locked: true, ..default() });
		world.spawn((
			PlayerDeathGlaze,
			BackgroundColor(death_glaze_color(0.5)),
			Visibility::Visible,
		));
		world
			.run_system_once(sync_player_death_glaze)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let (color, visibility) =
			world.query::<(&BackgroundColor, &Visibility)>().single(&world)?;
		assert_eq!(color.0, death_glaze_color(0.0));
		assert_eq!(*visibility, Visibility::Hidden);
		Ok(())
	}

	#[test]
	fn death_glaze_hides_when_gameplay_is_off() -> anyhow::Result<()> {
		let mut world = World::new();
		world.insert_resource(WorldPlayerRespawnState::with_pending(PendingPlayerRespawn::test(
			Vec3::ZERO,
			false,
		)));
		world.insert_resource(WorldGameplayEnabled(false));
		world.insert_resource(WorldMapView { open: true, close_locked: true, ..default() });
		world.spawn((
			PlayerDeathGlaze,
			BackgroundColor(death_glaze_color(0.5)),
			Visibility::Visible,
		));
		world
			.run_system_once(sync_player_death_glaze)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		assert!(world.resource::<WorldMapView>().open);
		assert!(world.resource::<WorldMapView>().close_locked);
		let (color, visibility) =
			world.query::<(&BackgroundColor, &Visibility)>().single(&world)?;
		assert_eq!(color.0, death_glaze_color(0.0));
		assert_eq!(*visibility, Visibility::Hidden);
		Ok(())
	}

	#[test]
	fn reset_first_spawn_offer_clears_the_session_flag() -> anyhow::Result<()> {
		let mut world = World::new();
		let mut state =
			WorldPlayerRespawnState::with_pending(PendingPlayerRespawn::test(Vec3::ZERO, true));
		state.first_spawn_offered = true;
		state.last_poi = Some(PoiId(9));
		world.insert_resource(state);
		world
			.run_system_once(reset_first_spawn_offer)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let state = world.resource::<WorldPlayerRespawnState>();
		assert!(!state.first_spawn_offered);
		assert!(state.last_poi.is_none());
		assert!(state.pending.is_none());
		Ok(())
	}

	#[test]
	fn a_stale_choice_after_session_exit_does_not_spawn() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let stale = world
			.resource::<WorldPlayerRespawnState>()
			.pending_identity()
			.ok_or_else(|| anyhow::anyhow!("pending identity"))?;
		world
			.run_system_once(reset_first_spawn_offer)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let mut state = world.resource_mut::<WorldPlayerRespawnState>();
		state.begin_arrival(
			ArrivalReason::Death { at: Vec3::new(3.0, 4.0, 5.0) },
			RespawnOrigin::began(None, false),
			0.0,
		);
		world.write_message(PlayerChoseRespawnPoi::new(stale, None));
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(live_player_count(&mut world), 0);
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_some());
		Ok(())
	}

	#[test]
	fn empty_registry_confirm_uses_the_fallback_ring() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let fallback_at = {
			let pending = world
				.resource::<WorldPlayerRespawnState>()
				.pending
				.as_ref()
				.ok_or_else(|| anyhow::anyhow!("pending"))?;
			assert!(pending.map_opened);
			assert!(pending.candidates.is_empty());
			assert!(pending.highlighted.is_none());
			assert_ne!(pending.fallback_at.xz(), pending.death_at.xz());
			pending.fallback_at
		};
		write_choice(&mut world, None)?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert_eq!(live_player_count(&mut world), 0);
		release_pending_placement(&mut world)?;
		let mut bodies = world.query_filtered::<&Transform, With<VegetationPlayer>>();
		let body = bodies.single(&world)?;
		assert_eq!(body.translation.xz(), fallback_at.xz());
		assert!(world.resource::<WorldPlayerRespawnState>().pending.is_none());
		Ok(())
	}

	#[test]
	fn picker_refreshes_when_pois_arrive() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		assert!(world
			.resource::<WorldPlayerRespawnState>()
			.pending
			.as_ref()
			.is_some_and(|pending| pending.candidates.is_empty()));

		let poi = world.spawn_empty().id();
		world.resource_mut::<PoiRegistry>().upsert(
			poi,
			poi_intelligence::Poi::new(PoiId(7), URBAN_POI).with_arrival_radius(8.0),
			Vec3::new(80.0, 4.0, 5.0),
			true,
			false,
		)?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let pending = world
			.resource::<WorldPlayerRespawnState>()
			.pending
			.as_ref()
			.ok_or_else(|| anyhow::anyhow!("pending"))?;
		assert_eq!(pending.candidates, vec![PoiId(7)]);
		assert_eq!(pending.highlighted, Some(PoiId(7)));
		Ok(())
	}

	#[test]
	fn registry_refresh_does_not_rearm_a_held_stick() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		{
			let mut state = world.resource_mut::<WorldPlayerRespawnState>();
			let pending = state.pending.as_mut().ok_or_else(|| anyhow::anyhow!("pending"))?;
			pending.stick_resting = false;
		}
		let poi = world.spawn_empty().id();
		world.resource_mut::<PoiRegistry>().upsert(
			poi,
			poi_intelligence::Poi::new(PoiId(7), URBAN_POI).with_arrival_radius(8.0),
			Vec3::new(80.0, 4.0, 5.0),
			true,
			false,
		)?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let pending = world
			.resource::<WorldPlayerRespawnState>()
			.pending
			.as_ref()
			.ok_or_else(|| anyhow::anyhow!("pending"))?;
		assert_eq!(pending.candidates, vec![PoiId(7)]);
		assert!(!pending.stick_resting, "a held stick must come home before the next flick");
		Ok(())
	}

	#[test]
	fn picker_drops_a_removed_highlight() -> anyhow::Result<()> {
		let mut world = discovery_respawn_world(0.2);
		let keep = world.spawn_empty().id();
		let gone = world.spawn_empty().id();
		world.resource_mut::<PoiRegistry>().upsert(
			keep,
			poi_intelligence::Poi::new(PoiId(1), URBAN_POI).with_arrival_radius(8.0),
			Vec3::new(80.0, 4.0, 5.0),
			true,
			false,
		)?;
		world.resource_mut::<PoiRegistry>().upsert(
			gone,
			poi_intelligence::Poi::new(PoiId(2), URBAN_POI).with_arrival_radius(8.0),
			Vec3::new(40.0, 4.0, 5.0),
			true,
			false,
		)?;
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		{
			let mut state = world.resource_mut::<WorldPlayerRespawnState>();
			let pending = state.pending.as_mut().unwrap();
			pending.highlighted = Some(PoiId(2));
			pending.highlighted_at = Some(Vec2::new(40.0, 5.0));
		}
		world.resource_mut::<PoiRegistry>().remove_entity(gone);
		world
			.run_system_once(respawn_world_player)
			.map_err(|error| anyhow::anyhow!("{error:?}"))?;
		let pending = world
			.resource::<WorldPlayerRespawnState>()
			.pending
			.as_ref()
			.ok_or_else(|| anyhow::anyhow!("pending"))?;
		assert_eq!(pending.candidates, vec![PoiId(1)]);
		assert_eq!(pending.highlighted, Some(PoiId(1)));
		Ok(())
	}

	#[test]
	fn a_stick_flick_is_measured_from_the_current_poi_not_the_player() {
		let current = PoiId(1);
		let east_of_current = PoiId(2);
		let east_of_player = PoiId(3);
		let picked = nearest_in_direction(
			Vec2::ZERO,
			Some(current),
			Vec2::X,
			&[
				(current, Vec2::ZERO),
				(east_of_current, Vec2::new(15.0, 0.0)),
				(east_of_player, Vec2::new(-40.0, 0.0)),
			],
		);
		assert_eq!(picked, Some(east_of_current));
	}
}
