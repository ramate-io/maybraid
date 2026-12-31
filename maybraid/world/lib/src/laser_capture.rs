//! Opt-in world playground stills. All recording overrides end with the session.
use std::path::PathBuf;

use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use firearm_user::FirearmUser;
use firearms::{FirearmWeaponSystems, LaserBeam, LaserStyle, Weapon, WeaponTrigger};
use maybraid_sky::{SkyClock, SKY_PHASE_DUSK, SKY_PHASE_NOON};
use maybraid_spawns_support::PendingActorSupport;
use player::{CameraFollow, Player};

pub(crate) fn configure(app: &mut App) {
	app.add_systems(PreUpdate, prepare.run_if(resource_added::<LaserCapture>))
		.add_systems(
			PostUpdate,
			shoot.run_if(resource_exists::<LaserCapture>).before(FirearmWeaponSystems::Fire),
		);
}

// Make the take independent of wall time while the world streams. Keep
// nearby enemies from ending the take before the second sky phase.
fn prepare(mut commands: Commands) {
	commands.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
		std::time::Duration::from_secs_f32(1. / 15.),
	));
	commands.insert_resource(crate::WorldWaypoints::default());
}

#[derive(Resource)]
pub(crate) struct LaserCapture {
	dir: PathBuf,
	style: LaserStyle,
	settle: u32,
	held: Option<Entity>,
	frame: u32,
	shots: usize,
}

impl LaserCapture {
	pub(crate) fn new(dir: PathBuf, style: LaserStyle, settle: u32) -> Self {
		Self { dir, style, settle, held: None, frame: 0, shots: 0 }
	}
}

#[allow(clippy::too_many_arguments)]
fn shoot(
	mut commands: Commands,
	mut take: ResMut<LaserCapture>,
	ready: Res<crate::WorldSurfaceReady>,
	mut sky: ResMut<SkyClock>,
	mut diagnostics: ResMut<world_player::PlaygroundDiag>,
	mut cameras: Query<&mut player_camera::FollowCamera>,
	mut players: Query<
		(&FirearmUser, &mut damage::Health),
		(
			With<Player>,
			With<world_player::Player>,
			With<CameraFollow>,
			Without<PendingActorSupport>,
		),
	>,
	mut guns: Query<(&mut Weapon, &mut WeaponTrigger)>,
	beams: Query<&LaserBeam>,
	pending: Query<(), With<Screenshot>>,
	mut exit: MessageWriter<AppExit>,
) {
	const VIEWS: [(&str, f32); 2] = [("noon.png", SKY_PHASE_NOON), ("dusk.png", SKY_PHASE_DUSK)];
	let Some(&(file, phase)) = VIEWS.get(take.shots) else {
		if pending.is_empty() {
			exit.write(AppExit::Success);
		}
		return;
	};
	if !ready.0 {
		return;
	}
	let Ok((player, mut health)) = players.single_mut() else { return };
	let Ok((mut gun, mut trigger)) = guns.get_mut(player.held) else { return };
	sky.paused = true;
	sky.phase = phase;
	if take.held != Some(player.held) {
		if let Err(err) = std::fs::create_dir_all(&take.dir) {
			error!("Unable to create laser capture directory: {err}");
			exit.write(AppExit::from_code(1));
			return;
		}
		diagnostics.hud = false;
		for mut camera in &mut cameras {
			camera.shoulder_offset = 1.2;
		}
		*health = damage::Health::from_max(1000.);
		if let Some(previous) = gun.laser {
			commands.entity(previous).try_despawn();
		}
		commands.entity(player.held).insert(take.style);
		*gun = Weapon::laser();
		take.held = Some(player.held);
		take.frame = 0;
		info!("Laser capture started with {:?}", take.style.family);
	}
	trigger.0 = true;
	let Some(beam) = gun.laser.and_then(|id| beams.get(id).ok()) else { return };
	if beam.age < beam.spec.max_time {
		return;
	}
	take.frame += 1;
	if take.frame >= take.settle.max(2) {
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(take.dir.join(file)));
		take.shots += 1;
		take.frame = 0;
	}
}
