//! Weapon sockets for a GPU-posed body. Only the gun owns a bone hierarchy.

use bevy::prelude::*;
use characters::LocomotionCapsule;

use crate::HeldFirearm;

/// On the heading child, alongside `CharacterRoot`. The page can consume the
/// current world-space hand targets before transform propagation.
#[derive(Component, Debug)]
pub struct PackedFirearmPose {
	anchor: Vec3,
	hands: Option<[Vec3; 2]>,
}

impl PackedFirearmPose {
	pub fn new(hull: LocomotionCapsule) -> Self {
		Self::at(hull, Vec3::new(-0.014, 0.557, 0.149))
	}

	/// Normalized Kin coordinates, from the feet in units of visual height.
	pub fn at(hull: LocomotionCapsule, anchor: Vec3) -> Self {
		let half = hull.half_height();
		let height = half + hull.preview_aabb().max.y;
		Self { anchor: anchor * height - Vec3::Y * half, hands: None }
	}

	/// Trigger (right hand) followed by support (left hand).
	pub fn hands(&self) -> Option<[Vec3; 2]> {
		self.hands
	}

	pub(crate) fn clear(&mut self) {
		self.hands = None;
	}

	pub(crate) fn place(
		&mut self,
		body: Vec3,
		facing: Vec3,
		rotation: Quat,
		held: &HeldFirearm,
		sockets: Option<(Vec3, Vec3)>,
	) -> Transform {
		let anchor = body + Quat::from_rotation_y(player::yaw_xz(facing)) * self.anchor;
		// Position the pending host at its owner even before the rig streams in.
		let center = sockets.map_or(Vec3::ZERO, |(trigger, grip)| trigger.lerp(grip, 0.55));
		let pose = Transform {
			translation: held.root_translation_for(anchor, rotation, center),
			rotation,
			scale: Vec3::splat(held.scale),
		};
		self.hands = sockets
			.map(|(trigger, grip)| [pose.transform_point(trigger), pose.transform_point(grip)]);
		pose
	}
}

#[cfg(test)]
mod tests {
	use std::f32::consts::{FRAC_PI_2, PI};

	use characters::{CharacterHeading, CharacterRoot};
	use firearms::{
		register_firearm_runtime, BoneMap, FireOnTrigger, FirearmRoot, FirearmWeaponSystems,
		MemberOf, ProjectileSource, RigRoot, Weapon, WeaponFired, WeaponLaunchPose, WeaponTrigger,
	};
	use player::{PlayerLook, PlayerYawOwner};

	use super::*;
	use crate::{pose_held_firearm, FirearmUser, FirearmUserSettings};

	#[test]
	fn heading_only_wearer_aims_and_fires_the_assembled_gun() -> anyhow::Result<()> {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, TransformPlugin))
			.add_systems(Update, pose_held_firearm)
			.configure_sets(
				PostUpdate,
				FirearmWeaponSystems::Fire.after(TransformSystems::Propagate),
			);
		register_firearm_runtime(&mut app);

		let world = app.world_mut();
		let origin = Vec3::new(71., 8., -34.);
		let body = world.spawn((Transform::from_translation(origin), Visibility::Inherited)).id();
		let gun = world
			.spawn((
				FirearmRoot,
				Transform::IDENTITY,
				Visibility::Inherited,
				HeldFirearm { scale: 0.25 },
				Weapon::bullet(),
				FireOnTrigger,
				WeaponTrigger(true),
				ProjectileSource(body),
			))
			.id();
		world.entity_mut(body).insert((
			PlayerLook { pitch: 0.3, ..default() },
			FirearmUser {
				held: gun,
				settings: FirearmUserSettings { aim_yaw_limit: PI, ..default() },
			},
		));
		let heading = world
			.spawn((
				ChildOf(body),
				CharacterRoot,
				CharacterHeading(Vec3::X),
				PlayerYawOwner::Wish,
				Transform::IDENTITY,
				PackedFirearmPose::new(LocomotionCapsule::HUMANOID),
			))
			.id();
		// The LOD host follows its wearer while the gun's rig is pending.
		app.update();
		let world = app.world_mut();
		let pending = world.get::<Transform>(gun).ok_or_else(|| anyhow::anyhow!("pending kit"))?;
		assert!(pending.translation.distance(origin) < 1.);
		assert!((pending.rotation * Vec3::Z).abs_diff_eq(Vec3::X, 1e-4));
		world.entity_mut(heading).insert(PlayerYawOwner::Look);
		assert!(world.get::<WeaponLaunchPose>(gun).is_some_and(|p| !p.is_ready()));
		let trigger = world.spawn((ChildOf(gun), Transform::from_xyz(0., 0., -0.4))).id();
		let grip = world.spawn((ChildOf(gun), Transform::from_xyz(0., 0., 0.4))).id();
		let barrel = world
			.spawn((ChildOf(gun), Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2))))
			.id();
		world.spawn((
			MemberOf(gun),
			RigRoot::default(),
			BoneMap {
				by_name: [
					("trigger_point".to_string(), trigger),
					("grip".to_string(), grip),
					("barrel".to_string(), barrel),
				]
				.into_iter()
				.collect(),
			},
		));
		app.update();
		let world = app.world_mut();
		let hands = world
			.get::<PackedFirearmPose>(heading)
			.and_then(PackedFirearmPose::hands)
			.ok_or_else(|| anyhow::anyhow!("missing hand targets"))?;
		for (target, socket) in hands.into_iter().zip([trigger, grip]) {
			let socket =
				world.get::<GlobalTransform>(socket).ok_or_else(|| anyhow::anyhow!("socket"))?;
			assert!(target.abs_diff_eq(socket.translation(), 1e-4));
		}
		let launch = world
			.get::<WeaponLaunchPose>(gun)
			.ok_or_else(|| anyhow::anyhow!("launch pose"))?;
		assert!(launch.is_ready());
		assert!(launch.origin.distance(origin) < 1.);
		assert!(launch.direction.abs_diff_eq(Quat::from_rotation_x(0.3) * Vec3::NEG_Z, 1e-4));
		assert!(world
			.resource_mut::<Messages<WeaponFired>>()
			.drain()
			.any(|shot| shot.shooter == body));

		world.entity_mut(body).insert(Visibility::Hidden);
		app.update();
		assert_eq!(app.world().get::<Visibility>(gun), Some(&Visibility::Hidden));
		app.world_mut().entity_mut(body).remove::<FirearmUser>();
		app.update();
		assert!(app
			.world()
			.get::<PackedFirearmPose>(heading)
			.is_some_and(|pose| pose.hands().is_none()));
		Ok(())
	}
}
