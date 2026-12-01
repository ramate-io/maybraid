//! Present an actual acquired Lubikan to the player who earned it.

use std::f32::consts::TAU;

use bevy::{light::NotShadowCaster, prelude::*};
use bikanwarda_encounter::EncounterUnlockAwarded;
use combat_hud::LubikanAcquired;
use encounters::EncounterOutcome;
use item_icons::ItemIconCache;
use lubikans::LubikanCatalog;
use maybraid_session::{SessionCapabilities, WorldPlaySessionEnded};
use maybraid_sky::SkyLightingPulse;
use world_player::Player;

use crate::item_icons::captured_lubikan_icon;

const SPIRIT_COUNT: u16 = 144;
const NEAR_SPIRIT_COUNT: u16 = 30;
const CANOPY_RADIUS_M: f32 = 96.0;
const EFFECT_SECONDS: f32 = 4.4;

#[derive(Component)]
struct RewardSpirit {
	origin: Vec3,
	drift: Vec3,
	initial: Vec3,
	phase: f32,
	delay: f32,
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
	icons: Option<Res<ItemIconCache>>,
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
	let icon = icons
		.as_deref()
		.and_then(|cache| captured_lubikan_icon(cache, award.account.definition()));
	popup.write(LubikanAcquired { label, icon });
	for spirit in &spirits {
		commands.entity(spirit).try_despawn();
	}
	let freed = award.outcome == EncounterOutcome::Freed;
	if let Some(sky) = sky.as_deref_mut() {
		if freed {
			sky.start(Vec3::new(1.23, 0.87, 0.55), 1.12, EFFECT_SECONDS);
		} else {
			sky.start_night(EFFECT_SECONDS);
		}
	}
	let (Some(at), Some(mut meshes), Some(mut materials)) = (award.origin, meshes, materials)
	else {
		return;
	};
	let mesh = meshes.add(blossom_mesh());
	let colors = if freed {
		[Color::srgb(1.0, 0.52, 0.24), Color::srgb(1.0, 0.75, 0.68), Color::srgb(1.0, 0.91, 0.58)]
	} else {
		[Color::srgb(0.45, 0.44, 1.0), Color::srgb(0.27, 0.77, 1.0), Color::srgb(0.77, 0.70, 1.0)]
	};
	let palette = colors.map(|color| {
		let linear = color.to_linear();
		materials.add(StandardMaterial {
			base_color: Color::linear_rgba(
				linear.red * 1.4,
				linear.green * 1.4,
				linear.blue * 1.4,
				0.76,
			),
			alpha_mode: AlphaMode::Add,
			unlit: true,
			cull_mode: None,
			..default()
		})
	});
	for index in 0..SPIRIT_COUNT {
		let spirit = reward_spirit(at, index, freed);
		commands.spawn((
			Name::new("encounter-reward-spirit"),
			Mesh3d(mesh.clone()),
			MeshMaterial3d(palette[usize::from(index) % palette.len()].clone()),
			NotShadowCaster,
			Transform::from_translation(spirit.origin).with_scale(Vec3::splat(0.001)),
			spirit,
		));
	}
}

fn blossom_mesh() -> Mesh {
	let petal = Mesh::from(Sphere::new(1.0).mesh().uv(6, 4));
	let mut flower = petal
		.clone()
		.transformed_by(Transform::from_scale(Vec3::new(0.17, 0.085, 0.17)));
	for index in 0..5 {
		let angle = index as f32 * TAU / 5.0;
		let lobe = petal.clone().transformed_by(Transform {
			translation: Vec3::new(angle.sin() * 0.36, 0.05, angle.cos() * 0.36),
			rotation: Quat::from_rotation_y(angle),
			scale: Vec3::new(0.23, 0.06, 0.43),
		});
		flower.merge(&lobe).expect("blossom lobes share one vertex layout");
	}
	flower
}

fn reward_spirit(at: Vec3, index: u16, freed: bool) -> RewardSpirit {
	let phase = f32::from(index) * 2.399_963_1;
	let radial = Vec3::new(phase.cos(), 0.0, phase.sin());
	let variation = f32::from(index * 19 % 47) / 46.0;
	let (radius, height, size) = if index < NEAR_SPIRIT_COUNT {
		let radius = 0.7 + f32::from(index) * 0.39;
		(radius, 2.6 + variation * 10.0, 0.35 + variation * 0.35)
	} else {
		let portion = (f32::from(index - NEAR_SPIRIT_COUNT) + 0.5)
			/ f32::from(SPIRIT_COUNT - NEAR_SPIRIT_COUNT);
		let radius = 9.0 + (CANOPY_RADIUS_M - 9.0) * portion.sqrt();
		(
			radius,
			7.5 + (0.055 + 0.35 * variation) * radius + 5.0 * f32::from(index % 3),
			0.58 + radius * 0.012 + variation * 0.42,
		)
	};
	let initial = if freed {
		Vec3::new(size, size * 0.76, size)
	} else {
		Vec3::new(size * 0.83, size * 0.86, size * 1.18)
	};
	RewardSpirit {
		origin: at + radial * radius + Vec3::Y * height,
		drift: radial * (0.38 + variation * 0.62) + Vec3::Y * (1.38 + variation * 2.15),
		initial,
		phase,
		delay: 0.07 + radius * 0.006 + variation * 0.11,
		age: 0.0,
	}
}

fn move_reward_spirits(
	time: Res<Time>,
	mut spirits: Query<(Entity, &mut Transform, &mut RewardSpirit)>,
	mut commands: Commands,
) {
	for (entity, mut transform, mut spirit) in &mut spirits {
		spirit.age += time.delta_secs();
		let age = spirit.age;
		if age >= EFFECT_SECONDS {
			commands.entity(entity).try_despawn();
			continue;
		}
		let t = (age - spirit.delay).max(0.0);
		let curl = spirit.phase + 1.23 * t;
		transform.translation =
			spirit.origin + spirit.drift * t + Vec3::new(curl.cos(), 0.0, curl.sin()) * t * 0.24;
		transform.rotation = Quat::from_euler(EulerRot::XYZ, 0.6 + t * 1.35, curl, spirit.phase);
		let presence = (t / 0.4).clamp(0.0, 1.0) * ((EFFECT_SECONDS - age) / 1.35).clamp(0.0, 1.0);
		transform.scale = spirit.initial * presence.max(0.001);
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

	#[test]
	fn reward_spirits_fill_a_bounded_roughly_hundred_meter_canopy() {
		let award = Vec3::new(1739.0, -348.0, 1019.0);
		let layout: Vec<_> = (0..SPIRIT_COUNT).map(|i| reward_spirit(award, i, true)).collect();
		assert!(layout.iter().any(|spirit| (spirit.origin - award).xz().length() > 92.0));
		assert!(layout.iter().any(|spirit| spirit.origin.y - award.y > 43.0));
		assert!(layout.iter().all(|spirit| {
			(spirit.origin - award).xz().length() <= CANOPY_RADIUS_M + 0.001
				&& spirit.origin.y > award.y
				&& spirit.delay < EFFECT_SECONDS * 0.3
		}));
	}
}
