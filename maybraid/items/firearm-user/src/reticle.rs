//! Project the barrel contact into HUD space, independent of world depth and zoom.
use avian3d::prelude::SpatialQueryFilter;
use bevy::prelude::*;
use damage::DamageApplied;
use firearms::{muzzle_world, BoneMap, FirearmMembers, FirearmRoot, RigRoot};
use lod_avian::{DistantHit, GameplayQuery, PhysicsInteractionLayer};
use player::CameraFollow;
use player_camera::{CameraController, FollowCamera};

use crate::pose::HeldFirearm;
use crate::FirearmUser;

const FLASH_SECS: f32 = 0.20;

#[derive(Component, Default)]
pub struct Reticle {
	flash_until: f32,
	lethal: bool,
	rest: Handle<Image>,
	hit: Handle<Image>,
	down: Handle<Image>,
}

impl Reticle {
	pub fn flashing(&self, now: f32) -> bool {
		now < self.flash_until
	}
}

pub fn spawn_reticle(commands: &mut Commands, assets: &AssetServer) -> Entity {
	let mark = Reticle {
		rest: assets.load("hud/inlay/aim.png"),
		hit: assets.load("hud/inlay/hit.png"),
		down: assets.load("hud/inlay/down.png"),
		..default()
	};
	commands
		.spawn((
			Name::new("reticle"),
			ImageNode::new(mark.rest.clone()),
			mark,
			Node {
				position_type: PositionType::Absolute,
				width: px(36),
				height: px(36),
				..default()
			},
			UiTransform::from_translation(Val2::percent(-50., -50.)),
			GlobalZIndex(50),
			Pickable::IGNORE,
			Visibility::Hidden,
		))
		.id()
}

pub(crate) fn ingest_hit_markers(
	time: Res<Time>,
	mut hits: MessageReader<DamageApplied>,
	followed: Query<Entity, With<CameraFollow>>,
	mut reticles: Query<&mut Reticle>,
) {
	let (Ok(shooter), Ok(mut reticle)) = (followed.single(), reticles.single_mut()) else {
		hits.clear();
		return;
	};
	let now = time.elapsed_secs();
	for hit in hits.read() {
		if hit.source != Some(shooter) || hit.target == shooter || hit.is_zero_effect() {
			continue;
		}
		reticle.lethal = hit.remaining <= 0. || (reticle.flashing(now) && reticle.lethal);
		reticle.flash_until = now + FLASH_SECS;
	}
}

fn hud_percent(ndc: Vec3) -> Option<Vec2> {
	if !ndc.is_finite() || !(0.0..=1.0).contains(&ndc.z) || ndc.xy().abs().max_element() > 1. {
		return None;
	}
	Some(Vec2::new(1. + ndc.x, 1. - ndc.y) * 50.)
}

pub(crate) fn update_reticle(
	time: Res<Time>,
	spatial: GameplayQuery,
	cameras: Query<
		(&Camera, &GlobalTransform, Option<&CameraController>),
		(With<Camera3d>, With<FollowCamera>),
	>,
	users: Query<(Entity, &FirearmUser), With<CameraFollow>>,
	guns: Query<&FirearmMembers, (With<HeldFirearm>, With<FirearmRoot>)>,
	maps: Query<&BoneMap, With<RigRoot>>,
	globals: Query<&GlobalTransform, Without<Camera3d>>,
	mut reticles: Query<(&Reticle, &mut ImageNode, &mut Node, &mut UiTransform, &mut Visibility)>,
) {
	let Ok((mark, mut image, mut node, mut pose, mut visibility)) = reticles.single_mut() else {
		return;
	};
	let project = || {
		let (camera, view, controller) = cameras.single().ok()?;
		if !camera.is_active || controller.is_some_and(|c| c.pov.is_map()) {
			return None;
		}
		let (owner, user) = users.single().ok()?;
		let (origin, direction) = barrel_ray(user.held, &guns, &maps, &globals)?;
		let filter = SpatialQueryFilter::from_mask([
			PhysicsInteractionLayer::Fixed,
			PhysicsInteractionLayer::Animated,
		])
		.with_excluded_entities([owner]);
		let range = match spatial.cast_ray(origin, direction, 100., true, &filter) {
			Some(DistantHit::Solid { distance, .. }) => distance,
			Some(DistantHit::Pending { .. }) => return None,
			None => 100.,
		};
		// The world camera can render to a reduced target. NDC maps directly
		// to the full HUD even when that target is smaller than the window.
		hud_percent(camera.world_to_ndc(view, origin + *direction * range)?)
	};
	let Some(point) = project() else {
		*visibility = Visibility::Hidden;
		return;
	};
	node.left = Val::Percent(point.x);
	node.top = Val::Percent(point.y);
	let now = time.elapsed_secs();
	let art = if mark.flashing(now) {
		if mark.lethal {
			&mark.down
		} else {
			&mark.hit
		}
	} else {
		&mark.rest
	};
	if &image.image != art {
		image.image = art.clone();
	}
	let pulse = ((mark.flash_until - now) / FLASH_SECS).clamp(0., 1.);
	pose.scale = Vec2::splat(1. + 0.32 * pulse * pulse);
	*visibility = Visibility::Inherited;
}

fn barrel_ray(
	held: Entity,
	guns: &Query<&FirearmMembers, (With<HeldFirearm>, With<FirearmRoot>)>,
	maps: &Query<&BoneMap, With<RigRoot>>,
	globals: &Query<&GlobalTransform, Without<Camera3d>>,
) -> Option<(Vec3, Dir3)> {
	let members = guns.get(held).ok()?;
	for member in members.iter() {
		let Ok(map) = maps.get(member) else {
			continue;
		};
		let Some(&barrel) = map.by_name.get("barrel") else {
			continue;
		};
		let Ok(global) = globals.get(barrel) else {
			continue;
		};
		let (muzzle, direction) = muzzle_world(global);
		let Ok(direction) = Dir3::new(direction) else {
			continue;
		};
		return Some((muzzle, direction));
	}
	None
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn projection_is_view_relative_and_rejects_invisible_points() {
		assert_eq!(hud_percent(Vec3::new(0., 0., 0.01)), Some(Vec2::splat(50.)));
		assert_eq!(hud_percent(Vec3::new(-0.5, 0.5, 1.)), Some(Vec2::splat(25.)));
		for pos in [Vec3::NAN, Vec3::NEG_Z, Vec3::X * 1.1, Vec3::Z * 1.1] {
			assert!(hud_percent(pos).is_none());
		}
	}

	#[test]
	fn volley_flashes_once_and_retains_down_confirmation() {
		let mut app = App::new();
		app.init_resource::<Time>()
			.add_message::<DamageApplied>()
			.add_systems(Update, ingest_hit_markers);
		let id = app.world_mut().spawn(Reticle::default()).id();
		let source = app.world_mut().spawn(CameraFollow).id();
		for remaining in [0., 5.] {
			app.world_mut().write_message(DamageApplied {
				source: Some(source),
				target: Entity::PLACEHOLDER,
				point: Vec3::ZERO,
				amount: 2.,
				applied: 2.,
				remaining,
			});
		}
		app.update();
		let mark = app.world().get::<Reticle>(id).unwrap();
		assert!(mark.lethal && mark.flashing(0.1));
		assert!(!mark.flashing(FLASH_SECS));
	}
}
