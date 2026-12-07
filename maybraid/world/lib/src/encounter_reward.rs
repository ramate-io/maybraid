//! Present an actual acquired Lubikan to the player who earned it.

use std::f32::consts::{PI, TAU};

use avian3d::prelude::{Sensor, SpatialQuery};
use bevy::{ecs::system::SystemParam, light::NotShadowCaster, prelude::*};
use bikanwarda_encounter::EncounterUnlockAwarded;
use combat_hud::LubikanAcquired;
use damage::Health;
use encounters::EncounterOutcome;
use item_icons::{CaptureId, ItemIconCache};
use lod_avian::PhysicsInteractionLayer;
use lubikans::LubikanCatalog;
use maybraid_session::{SessionCapabilities, WorldPlaySessionEnded};
use maybraid_sky::SkyLightingPulse;
use world_player::Player;

const SPIRIT_COUNT: u16 = 144;
const NEAR_SPIRIT_COUNT: u16 = 30;
const CANOPY_RADIUS_M: f32 = 96.0;
const EFFECT_SECONDS: f32 = 4.4;

#[derive(Component)]
struct RewardSpirit {
	origin: Vec3,
	initial: Vec3,
	phase: f32,
	delay: f32,
	age: f32,
	motion: RewardMotion,
}

#[derive(Clone, Copy)]
enum RewardMotion {
	Petal { landing: Vec3, fall_secs: f32 },
	Bolt { period: f32, drop: f32 },
}

/// Sample each landing once on the same fixed scene the player walks on.
#[derive(SystemParam)]
struct PetalGround<'w, 's> {
	spatial: Option<SpatialQuery<'w, 's>>,
	excluded: Query<'w, 's, (), Or<(With<Sensor>, With<Health>)>>,
}

impl PetalGround<'_, '_> {
	fn floor(&self, point: Vec3) -> Option<f32> {
		let top = point.y + CANOPY_RADIUS_M;
		self.spatial
			.as_ref()?
			.cast_ray_predicate(
				Vec3::new(point.x, top, point.z),
				Dir3::NEG_Y,
				CANOPY_RADIUS_M * 2.0,
				false,
				&PhysicsInteractionLayer::Fixed.query_filter(),
				&|entity| !self.excluded.contains(entity),
			)
			.map(|hit| top - hit.distance)
	}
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
	ground: PetalGround,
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
	let definition = award.account.definition();
	let Some(label) = catalog.label(definition) else { return };
	let icon = catalog
		.get(definition)
		.and_then(|entry| entry.silhouette)
		.and_then(|id| icons.as_deref()?.silhouette(&CaptureId::new(id)));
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
	let meshes = if freed {
		let blossom = meshes.add(blossom_mesh());
		[blossom.clone(), blossom.clone(), blossom]
	} else {
		std::array::from_fn(|variant| meshes.add(lightning_mesh(variant)))
	};
	let colors = if freed {
		[Color::srgb(1.0, 0.52, 0.24), Color::srgb(1.0, 0.75, 0.68), Color::srgb(1.0, 0.91, 0.58)]
	} else {
		[Color::srgb(1.0, 0.03, 0.06), Color::srgb(1.0, 0.16, 0.17), Color::srgb(1.0, 0.34, 0.31)]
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
		let variant = usize::from(index) % palette.len();
		let spirit = reward_spirit(at, index, freed, |point| ground.floor(point));
		commands.spawn((
			Name::new("encounter-reward-spirit"),
			Mesh3d(meshes[variant].clone()),
			MeshMaterial3d(palette[variant].clone()),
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

/// Merged thin strokes share one mesh per variant. Short forks branch off an
/// uneven spine, all in local metres measured upward from the tip.
fn lightning_mesh(variant: usize) -> Mesh {
	let mut points = [Vec3::ZERO; 8];
	for (index, point) in points.iter_mut().enumerate().skip(1) {
		let stagger = ((index * 7 + variant * 5) % 13) as f32 / 13.0 - 0.5;
		let skew = ((index * 11 + variant * 7) % 13) as f32 / 13.0 - 0.5;
		*point = Vec3::new(stagger * 0.37, index as f32 / 7.0, skew * 0.24);
	}
	let mut bolt = lightning_stroke(points[0], points[1], 0.023);
	for pair in points[1..].windows(2) {
		bolt.merge(&lightning_stroke(pair[0], pair[1], 0.023))
			.expect("lightning strokes share one vertex layout");
	}
	for index in [2, 4, 6] {
		let start = points[index];
		let side = if (index / 2 + variant) % 2 == 0 { 1.0 } else { -1.0 };
		let elbow = start + Vec3::new(side * 0.15, -0.07, 0.07);
		let end = elbow + Vec3::new(side * 0.13, -0.16, -0.12);
		bolt.merge(&lightning_stroke(start, elbow, 0.014))
			.expect("lightning strokes share one vertex layout");
		bolt.merge(&lightning_stroke(elbow, end, 0.009))
			.expect("lightning strokes share one vertex layout");
	}
	bolt
}

fn lightning_stroke(start: Vec3, end: Vec3, width: f32) -> Mesh {
	let span = end - start;
	Mesh::from(Cuboid::new(width, span.length() + width * 0.5, width)).transformed_by(
		Transform::from_translation(start + span * 0.5)
			.with_rotation(Quat::from_rotation_arc(Vec3::Y, span.normalize())),
	)
}

fn reward_spirit(
	at: Vec3,
	index: u16,
	freed: bool,
	floor: impl FnOnce(Vec3) -> Option<f32>,
) -> RewardSpirit {
	let phase = f32::from(index) * 2.399_963_1;
	let radial = Vec3::new(phase.cos(), 0.0, phase.sin());
	let variation = f32::from(index * 19 % 47) / 46.0;
	let near = index < NEAR_SPIRIT_COUNT;
	let radius = if near {
		0.7 + f32::from(index) * 0.39
	} else {
		let portion = (f32::from(index - NEAR_SPIRIT_COUNT) + 0.5)
			/ f32::from(SPIRIT_COUNT - NEAR_SPIRIT_COUNT);
		9.0 + (CANOPY_RADIUS_M - 9.0) * portion.sqrt()
	};
	let anchor = at + radial * radius;
	let (origin, initial, delay, motion) = if freed {
		let (height, size, fall_secs) = if near {
			(2.6 + variation * 6.3, 0.35 + variation * 0.35, 1.7 + variation * 1.55)
		} else {
			(
				12.0 + (0.080 + 0.30 * variation) * radius + 5.0 * f32::from(index % 3),
				0.58 + radius * 0.012 + variation * 0.42,
				2.85 + variation * 0.40,
			)
		};
		let mut landing = anchor + radial * (0.30 + variation * 0.85);
		let (start_y, fall_secs) = match floor(landing) {
			Some(ground) => {
				landing.y = ground + 0.10;
				(landing.y + height, fall_secs)
			}
			None => {
				// Unstreamed terrain supplies no landing. Keep descending
				// through the fade rather than resting on an airborne plane.
				landing.y = at.y - 18.0;
				(at.y + height, EFFECT_SECONDS + 0.8)
			}
		};
		(
			Vec3::new(anchor.x, start_y, anchor.z),
			Vec3::new(size, size * 0.76, size),
			0.06 + radius * 0.005 + variation * 0.10,
			RewardMotion::Petal { landing, fall_secs },
		)
	} else {
		let height = 10.0 + (0.055 + 0.40 * variation) * radius + 6.5 * f32::from(index % 3);
		let length = 3.6 + radius * 0.066 + variation * 2.2;
		(
			anchor + Vec3::Y * height,
			Vec3::new(2.2 + length * 0.055, length, 2.2 + length * 0.055),
			0.10 + f32::from(index * 17 % 83) * 0.013,
			RewardMotion::Bolt { period: 0.78 + variation * 0.65, drop: height.min(19.0) * 0.74 },
		)
	};
	RewardSpirit { origin, initial, phase, delay, age: 0.0, motion }
}

fn petal_pose(spirit: &RewardSpirit, landing: Vec3, fall_secs: f32, t: f32) -> (Vec3, Quat) {
	let rest = Quat::from_rotation_y(spirit.phase);
	if t >= fall_secs {
		return (landing, rest);
	}
	let progress = (t / fall_secs).clamp(0.0, 1.0);
	let curl = spirit.phase + 1.75 * t;
	let flutter = (progress * PI).sin() * 0.54;
	let position =
		spirit.origin.lerp(landing, progress) + Vec3::new(curl.cos(), 0.0, curl.sin()) * flutter;
	let air = Quat::from_euler(EulerRot::XYZ, 0.18 + 1.25 * curl.sin(), curl, spirit.phase);
	(position, air.slerp(rest, ((progress - 0.82) / 0.18).clamp(0.0, 1.0)))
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
		let t = age - spirit.delay;
		let remaining = EFFECT_SECONDS - age;
		match spirit.motion {
			RewardMotion::Petal { landing, fall_secs } => {
				let (position, rotation) = petal_pose(&spirit, landing, fall_secs, t.max(0.0));
				let presence = (t / 0.28).clamp(0.0, 1.0) * (remaining / 0.64).clamp(0.0, 1.0);
				transform.translation = position;
				transform.rotation = rotation;
				transform.scale = spirit.initial * presence.max(0.001);
			}
			RewardMotion::Bolt { period, drop } => {
				let pulse = t.max(0.0).rem_euclid(period);
				let descent = (pulse / 0.44).clamp(0.0, 1.0);
				let strength = (pulse / 0.095).clamp(0.0, 1.0)
					* ((0.44 - pulse) / 0.22).clamp(0.0, 1.0)
					* (remaining / 0.48).clamp(0.0, 1.0);
				transform.translation = spirit.origin - Vec3::Y * (descent * drop);
				transform.rotation =
					Quat::from_rotation_y(spirit.phase + 0.9 * (t / period).floor());
				transform.scale = spirit.initial * strength.max(0.001);
			}
		}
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
		assert_eq!(notices, ["Bikanwarda (Ward)"]);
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
		let layout: Vec<_> = (0..SPIRIT_COUNT)
			.map(|i| reward_spirit(award, i, true, |_| Some(award.y - 2.5)))
			.collect();
		assert!(layout.iter().any(|spirit| (spirit.origin - award).xz().length() > 92.0));
		assert!(layout.iter().any(|spirit| spirit.origin.y - award.y > 43.0));
		assert!(layout.iter().all(|spirit| {
			(spirit.origin - award).xz().length() <= CANOPY_RADIUS_M + 0.001
				&& spirit.origin.y > award.y
				&& spirit.delay < EFFECT_SECONDS * 0.3
		}));
	}

	#[test]
	fn petals_fall_to_cached_support_at_near_and_far_anchors() -> anyhow::Result<()> {
		let award = Vec3::new(1739.0, -348.0, 1019.0);
		let ground = -352.8;
		for index in [17, SPIRIT_COUNT - 1] {
			let petal = reward_spirit(award, index, true, |_| Some(ground));
			let RewardMotion::Petal { landing, fall_secs } = petal.motion else {
				return Err(anyhow::anyhow!("expected a Ward petal"));
			};
			let mid = petal_pose(&petal, landing, fall_secs, fall_secs * 0.5).0;
			assert!(petal.origin.y > mid.y && mid.y > landing.y);
			assert!((landing.y - ground - 0.10).abs() < 0.0001);
			assert!(petal.delay + fall_secs < EFFECT_SECONDS - 0.25);
			assert_eq!(petal_pose(&petal, landing, fall_secs, fall_secs + 0.5).0, landing);
		}
		Ok(())
	}

	#[test]
	fn unsupported_petals_keep_falling_and_bolts_do_not_probe() -> anyhow::Result<()> {
		let award = Vec3::new(1739.0, -348.0, 1019.0);
		let drifting = reward_spirit(award, 80, true, |_| None);
		let RewardMotion::Petal { landing, fall_secs } = drifting.motion else {
			return Err(anyhow::anyhow!("expected a Ward petal"));
		};
		let end = EFFECT_SECONDS - drifting.delay;
		let early = petal_pose(&drifting, landing, fall_secs, end - 0.25).0;
		let late = petal_pose(&drifting, landing, fall_secs, end).0;
		assert!(early.y > late.y && late.y > landing.y);

		let probed = std::cell::Cell::new(false);
		let bolt = reward_spirit(award, 90, false, |_| {
			probed.set(true);
			None
		});
		assert!(!probed.get());
		assert!(matches!(bolt.motion, RewardMotion::Bolt { drop, .. } if drop > 0.0));
		Ok(())
	}
}
