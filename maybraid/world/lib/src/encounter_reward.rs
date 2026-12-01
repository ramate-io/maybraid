//! Present an actual acquired Lubikan to the player who earned it.

use bevy::prelude::*;
use bikanwarda_encounter::EncounterUnlockAwarded;
use combat_hud::LubikanAcquired;
use encounters::EncounterOutcome;
use lubikans::LubikanCatalog;
use maybraid_session::{SessionCapabilities, WorldPlaySessionEnded};
use maybraid_sky::SkyLightingPulse;
use world_player::Player;

const SPIRIT_COUNT: u16 = 40;
const EFFECT_SECONDS: f32 = 4.4;

#[derive(Component)]
struct RewardSpirit {
	origin: Vec3,
	drift: Vec3,
	initial: Vec3,
	phase: f32,
	age: f32,
}

pub(crate) fn configure(app: &mut App) {
	app.add_message::<LubikanAcquired>()
		.add_systems(Last, present_reward)
		.add_systems(Update, move_reward_spirits);
}

#[allow(clippy::too_many_arguments)]
fn present_reward(
	mut awards: MessageReader<EncounterUnlockAwarded>,
	mut session_ended: MessageReader<WorldPlaySessionEnded>,
	session: Option<Res<SessionCapabilities>>,
	players: Query<Entity, With<Player>>,
	catalog: Res<LubikanCatalog>,
	mut popup: MessageWriter<LubikanAcquired>,
	mut sky: Option<ResMut<SkyLightingPulse>>,
	meshes: Option<ResMut<Assets<Mesh>>>,
	materials: Option<ResMut<Assets<StandardMaterial>>>,
	spirits: Query<Entity, With<RewardSpirit>>,
	mut commands: Commands,
) {
	if session_ended.read().last().is_some()
		|| session.as_ref().is_some_and(|session| !session.streaming_enabled())
	{
		awards.clear();
		if let Some(sky) = sky.as_mut().filter(|sky| sky.is_active()) {
			sky.clear();
		}
		for spirit in &spirits {
			commands.entity(spirit).try_despawn();
		}
		return;
	}
	let Ok(player) = players.single() else {
		awards.clear();
		return;
	};
	let Some(award) = awards
		.read()
		.filter(|award| award.first_grant && award.recipient == player)
		.last()
	else {
		return;
	};
	let Some(label) = catalog.label(award.account.definition()) else { return };
	popup.write(LubikanAcquired { label });
	for spirit in &spirits {
		commands.entity(spirit).try_despawn();
	}
	let freed = award.outcome == EncounterOutcome::Freed;
	if let Some(sky) = sky.as_deref_mut() {
		let (tint, brightness) = if freed {
			(Vec3::new(1.23, 0.87, 0.55), 1.12)
		} else {
			(Vec3::new(0.50, 0.61, 0.91), 0.37)
		};
		sky.start(tint, brightness, EFFECT_SECONDS);
	}
	let (Some(at), Some(mut meshes), Some(mut materials)) = (award.origin, meshes, materials)
	else {
		return;
	};
	let mesh = meshes.add(Sphere::new(1.0).mesh().uv(8, 4));
	let colors = if freed {
		[Color::srgb(1.0, 0.52, 0.24), Color::srgb(1.0, 0.75, 0.68), Color::srgb(1.0, 0.91, 0.58)]
	} else {
		[Color::srgb(0.45, 0.44, 1.0), Color::srgb(0.27, 0.77, 1.0), Color::srgb(0.77, 0.70, 1.0)]
	};
	let palette = colors.map(|color| {
		let linear = color.to_linear();
		materials.add(StandardMaterial {
			base_color: color.with_alpha(0.88),
			emissive: LinearRgba::rgb(linear.red * 3.5, linear.green * 3.5, linear.blue * 3.5),
			alpha_mode: AlphaMode::Add,
			unlit: true,
			..default()
		})
	});
	for i in 0..SPIRIT_COUNT {
		let phase = f32::from(i) * 2.399_963_1;
		let radius = f32::from(i % 9) * 0.36 + 0.4;
		let radial = Vec3::new(phase.cos(), 0.0, phase.sin());
		let origin = at + radial * radius + Vec3::Y * f32::from(i % 7) * 0.58;
		let drift =
			radial * (0.45 + f32::from(i % 6) * 0.31) + Vec3::Y * (1.48 + f32::from(i % 8) * 0.29);
		let size = 0.19 + f32::from(i % 5) * 0.044;
		let initial = if freed {
			Vec3::new(size * 1.28, size * 0.34, size)
		} else {
			Vec3::new(size * 0.55, size * 1.48, size * 0.55)
		};
		commands.spawn((
			Name::new("encounter-reward-spirit"),
			Mesh3d(mesh.clone()),
			MeshMaterial3d(palette[usize::from(i) % palette.len()].clone()),
			Transform::from_translation(origin).with_scale(initial * 0.03),
			RewardSpirit { origin, drift, initial, phase, age: 0.0 },
		));
	}
}

fn move_reward_spirits(
	time: Res<Time>,
	mut spirits: Query<(Entity, &mut Transform, &mut RewardSpirit)>,
	mut commands: Commands,
) {
	for (entity, mut transform, mut spirit) in &mut spirits {
		spirit.age += time.delta_secs();
		let t = spirit.age;
		if t >= EFFECT_SECONDS {
			commands.entity(entity).try_despawn();
			continue;
		}
		let curl = spirit.phase + 1.8 * t;
		transform.translation =
			spirit.origin + spirit.drift * t + Vec3::new(curl.cos(), 0.0, curl.sin()) * t * 0.34;
		transform.rotation = Quat::from_euler(EulerRot::XYZ, t * 2.4, curl, spirit.phase);
		transform.scale = spirit.initial
			* (t / 0.4).clamp(0.0, 1.0)
			* ((EFFECT_SECONDS - t) / 1.3).clamp(0.0, 1.0);
	}
}

#[cfg(test)]
mod tests {
	use bevy::ecs::message::MessageCursor;

	use super::*;

	#[test]
	fn first_local_award_presents_once_and_exit_clears_world_effects() {
		let mut app = App::new();
		let definition = bikanwarda_lubikans::ward_definition();
		let mut catalog = LubikanCatalog::default();
		catalog.register(definition);
		app.add_plugins(MinimalPlugins)
			.insert_resource(catalog)
			.init_resource::<SkyLightingPulse>()
			.init_resource::<Assets<Mesh>>()
			.init_resource::<Assets<StandardMaterial>>()
			.add_message::<EncounterUnlockAwarded>()
			.add_message::<WorldPlaySessionEnded>();
		configure(&mut app);
		let player = app.world_mut().spawn(Player).id();
		let other = app.world_mut().spawn_empty().id();
		let award = EncounterUnlockAwarded {
			recipient: player,
			account: lubikans::LubikanAccountId::unique(definition.id),
			first_grant: true,
			outcome: EncounterOutcome::Freed,
			origin: Some(Vec3::new(1700.0, -340.0, 1000.0)),
		};
		app.world_mut()
			.write_message(EncounterUnlockAwarded { recipient: other, ..award });
		app.world_mut()
			.write_message(EncounterUnlockAwarded { first_grant: false, ..award });
		app.update();
		let mut popups = MessageCursor::<LubikanAcquired>::default();
		assert_eq!(popups.read(app.world().resource::<Messages<LubikanAcquired>>()).count(), 0);
		assert!(!app.world().resource::<SkyLightingPulse>().is_active());
		app.world_mut().write_message(award);
		app.update();
		let notices: Vec<_> = popups
			.read(app.world().resource::<Messages<LubikanAcquired>>())
			.map(|notice| notice.label)
			.collect();
		assert_eq!(notices, ["Bikanwarda Ward"]);
		assert!(app.world().resource::<SkyLightingPulse>().is_active());
		let mut particles = app.world_mut().query::<&RewardSpirit>();
		assert_eq!(particles.iter(app.world()).count(), usize::from(SPIRIT_COUNT));
		app.update();
		assert_eq!(popups.read(app.world().resource::<Messages<LubikanAcquired>>()).count(), 0);

		app.world_mut().write_message(WorldPlaySessionEnded);
		app.update();
		assert!(!app.world().resource::<SkyLightingPulse>().is_active());
		assert_eq!(particles.iter(app.world()).count(), 0);
	}
}
