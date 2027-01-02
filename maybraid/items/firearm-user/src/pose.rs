//! Stock-at-shoulder pose and spawn helpers.

use bevy::prelude::*;
use bevy::shape::Aabb3d;
use bevy::transform::helper::TransformHelper;
use characters::{
	BoneMap, CharacterHeading, CharacterMembers, CharacterRig, CharacterRigRole, CharacterRoot,
	RigSkeletonKind,
};
use firearms::{
	firearm_bounds, FireOnTrigger, FirearmMembers, FirearmRoot, ProjectileSource, WeaponTrigger,
};
use lod::{LodRef, LodScene, LodSceneLevel};
use maybraid_equipment::EquippedItemHandler;
use player::{wrap_pi, yaw_xz, PlayerLook, PlayerOpticAds, PlayerUse, PlayerYawOwner};

use crate::hold::HoldingArms;
use crate::weapon::{LiveWeapon, RecoilPattern};
use crate::{FirearmUser, FirearmUserSettings, PackedFirearmPose};

#[derive(Component, Clone, Copy, Debug)]
pub struct HeldFirearm {
	pub scale: f32,
}

impl HeldFirearm {
	pub fn root_translation_for(&self, anchor: Vec3, rotation: Quat, socket_local: Vec3) -> Vec3 {
		anchor - rotation * (socket_local * self.scale)
	}
}

pub fn authored_length(bounds: Aabb3d) -> f32 {
	let size = bounds.max - bounds.min;
	size.x.max(size.y).max(size.z).max(1e-3)
}

pub fn held_scale_from_bounds(bounds: Aabb3d, held_length: f32) -> f32 {
	(held_length / authored_length(bounds)).clamp(0.15, 1.0)
}

pub fn spawn_held_firearm(commands: &mut Commands, user: Entity) -> Entity {
	spawn_held_firearm_with(commands, user, FirearmUserSettings::default())
}

pub fn spawn_held_firearm_with(
	commands: &mut Commands,
	user: Entity,
	settings: FirearmUserSettings,
) -> Entity {
	let kit = crate::GeneratedFirearm::from_spec(character_items::FirearmSpec::default());
	spawn_held_kit(commands, user, settings, kit, LiveWeapon::default())
}

pub fn spawn_held_kit<T>(
	commands: &mut Commands,
	user: Entity,
	settings: FirearmUserSettings,
	kit: T,
	live: LiveWeapon,
) -> Entity
where
	T: firearms::FirearmComponents + Clone + Default + Send + Sync + 'static,
{
	let bounds = firearm_bounds(&kit);
	let scale = held_scale_from_bounds(bounds, settings.held_length);
	// A held kit travels with its wielder. Spawn its fixed high-detail
	// members immediately, so socket reparenting cannot strand a pending
	// LOD mesh on the old branch after its receiver has already loaded.
	let root = commands
		.spawn((characters::AssemblyRoot, FirearmRoot, Transform::IDENTITY, Visibility::Inherited))
		.id();
	let identity = Transform::IDENTITY;
	let lod_ref = LodRef {
		entity: root,
		previous_transform: &identity,
		current_transform: &identity,
		bounds: &bounds,
	};
	let level = LodSceneLevel::High;
	for rig in kit.rig_nodes_for_level(level).flatten() {
		commands
			.spawn_scene((rig.host_contents(&lod_ref), rig.scene.clone().scene()))
			.insert((ChildOf(root), Visibility::Inherited));
	}
	for part in [
		kit.body_nodes_for_level(level),
		kit.barrel_nodes_for_level(level),
		kit.trigger_box_nodes_for_level(level),
		kit.grip_nodes_for_level(level),
		kit.stock_nodes_for_level(level),
		kit.sight_nodes_for_level(level),
	]
	.into_iter()
	.flat_map(|nodes| nodes.flatten())
	{
		commands
			.spawn_scene((part.host_contents(&lod_ref), part.scene.clone().scene()))
			.insert((ChildOf(root), Visibility::Inherited));
	}
	commands.entity(root).insert((
		Name::new("held-firearm"),
		live.weapon,
		live.payload,
		live.fire,
		live.recoil,
		RecoilPattern::from_seed(live.recoil_seed),
		live,
		FireOnTrigger,
		WeaponTrigger(false),
		ProjectileSource(user),
		HeldFirearm { scale },
	));
	if let Some(style) = live.laser_style() {
		commands.entity(root).insert_if_new(style);
	}
	let mut entity = commands.entity(user);
	entity.insert((
		FirearmUser { held: root, settings },
		PlayerUse { driver: root },
		PlayerOpticAds,
	));
	EquippedItemHandler::Firearm.install(&mut entity);
	root
}

pub fn stamp_holding_arms(
	mut commands: Commands,
	users: Query<(), With<FirearmUser>>,
	visuals: Query<(&CharacterMembers, &ChildOf), With<CharacterRoot>>,
	rigs: Query<(Entity, &CharacterRig), Without<HoldingArms>>,
) {
	for (members, child_of) in &visuals {
		if users.get(child_of.parent()).is_err() {
			continue;
		}
		for member in members.iter() {
			let Ok((entity, rig)) = rigs.get(member) else {
				continue;
			};
			if rig.role == CharacterRigRole::Body && rig.skeleton == RigSkeletonKind::Humanoid {
				commands.entity(entity).insert(HoldingArms);
			}
		}
	}
}

pub(crate) fn clamped_aim_yaw(facing: Vec3, look: Vec3, aim_yaw_limit: f32) -> f32 {
	let face = yaw_xz(facing);
	let delta = wrap_pi(yaw_xz(look) - face).clamp(-aim_yaw_limit, aim_yaw_limit);
	face + delta
}

pub(crate) fn gun_aim_rotation_for(
	facing: Vec3,
	look: Vec3,
	pitch: f32,
	track_look: bool,
	aim_yaw_limit: f32,
) -> Quat {
	let yaw = if track_look { yaw_xz(look) } else { clamped_aim_yaw(facing, look, aim_yaw_limit) };
	// PlayerLook's positive pitch raises the camera's -Z view. The firearm's
	// bore is +Z, so it needs the opposite local X rotation to rise with it.
	Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch)
}

fn right_shoulder_anchor(
	left_origin: Vec3,
	right_origin: Vec3,
	facing: Vec3,
	arm_length: f32,
	settings: &FirearmUserSettings,
) -> Vec3 {
	let mid = (left_origin + right_origin) * 0.5;
	let right = (right_origin - left_origin).normalize_or(Vec3::X);
	let forward = Vec3::new(facing.x, 0.0, facing.z).normalize_or(Vec3::Z);
	let half_width = left_origin.distance(right_origin) * 0.5;
	mid + right * (half_width * settings.stock_along_right_chest)
		+ forward * (arm_length * settings.stock_forward_of_arm_reach)
}

/// Keep the sight below and to the right of the eyes at the hip, with
/// enough eye relief for the camera to blend onto the bore. Framing is
/// in view space so tilting the stock uphill cannot sweep the sight
/// backwards through the head. Gun +Z is forward and -X is camera right.
fn first_person_sight_anchor(eyes: Vec3, rotation: Quat, back: f32) -> Vec3 {
	eyes + rotation * Vec3::new(-0.10, -0.11, back + 0.09)
}

fn carry_scale(model: GlobalTransform, shoulder_fit: f32) -> f32 {
	let stature = model.affine().transform_vector3(Vec3::Y).length();
	(shoulder_fit * (stature / 1.9).max(1.)).min(2.6)
}

pub fn pose_held_firearm(
	users: Query<
		(&FirearmUser, &PlayerLook, Option<&Visibility>, Option<&damage::Health>),
		Without<HeldFirearm>,
	>,
	mut visuals: Query<
		(
			&Transform,
			&CharacterHeading,
			Option<&CharacterMembers>,
			&ChildOf,
			Option<&Children>,
			Option<&mut PackedFirearmPose>,
			Option<&PlayerYawOwner>,
		),
		(
			With<CharacterRoot>,
			Without<HeldFirearm>,
			Without<characters::AnimBone>,
			Or<(With<CharacterMembers>, With<PackedFirearmPose>)>,
		),
	>,
	kin: Query<&characters::kin::KinAnimated>,
	maps: Query<&BoneMap, Without<HeldFirearm>>,
	gun_members: Query<
		(Option<&FirearmMembers>, &HeldFirearm),
		(With<FirearmRoot>, With<HeldFirearm>, Without<CharacterRoot>),
	>,
	mut transforms: ParamSet<(
		TransformHelper,
		Query<
			(&mut Transform, Option<&mut Visibility>),
			(With<FirearmRoot>, With<HeldFirearm>, Without<CharacterRoot>),
		>,
	)>,
) {
	trace!(
		"pose candidates users={} visuals={} guns={}",
		users.iter().count(),
		visuals.iter().count(),
		gun_members.iter().count()
	);
	for (visual, heading, members, child_of, children, mut packed, yaw_owner) in &mut visuals {
		if let Some(pose) = packed.as_deref_mut() {
			pose.clear();
		}
		let Ok((user, look, visibility, health)) = users.get(child_of.parent()) else {
			continue;
		};
		let Ok((gun_members, held)) = gun_members.get(user.held) else {
			continue;
		};
		let facing = heading.facing(visual);
		// Unengaged NPCs keep their last combat look. Carry the gun with the
		// moving body until combat takes ownership of the heading again.
		let rotation = if packed.is_some() && yaw_owner == Some(&PlayerYawOwner::Wish) {
			Quat::from_rotation_y(yaw_xz(facing))
		} else {
			let look_dir = Quat::from_axis_angle(Vec3::Y, look.yaw) * -Vec3::Z;
			gun_aim_rotation_for(
				facing,
				look_dir,
				look.pitch,
				look.first_person,
				user.settings.aim_yaw_limit,
			)
		};
		let current = transforms.p0();
		if let Some(mut pose) = packed {
			let Ok(body) = current.compute_global_transform(child_of.parent()) else { continue };
			let socket =
				|name| firearm_landmark_local(user.held, gun_members?, &maps, &current, name);
			let sockets = socket("trigger_point").zip(socket(user.settings.grip_socket));
			let transform = pose.place(body.translation(), facing, rotation, held, sockets);
			drop(current);
			if let Ok((mut gun, visible)) = transforms.p1().get_mut(user.held) {
				gun.set_if_neq(transform);
				if let Some(mut visible) = visible {
					// Held kits are world-space roots and do not inherit the body's visibility.
					let hidden = visibility == Some(&Visibility::Hidden)
						|| health.is_some_and(|hp| hp.current <= 0.);
					visible.set_if_neq(if hidden {
						Visibility::Hidden
					} else {
						Visibility::Inherited
					});
				}
			}
			continue;
		}
		let (Some(members), Some(gun_members)) = (members, gun_members) else { continue };
		let wearer = children
			.and_then(|c| c.iter().find(|id| kin.get(*id).is_ok_and(|k| k.has_gun_hands())));
		trace!("held {:?} wearer={wearer:?}", user.held);
		let mut held = *held;
		let first_person = || {
			let eyes = if let Some(actor) = wearer {
				current
					.compute_global_transform(actor)
					.ok()?
					.transform_point(kin.get(actor).ok()?.sight_origin())
			} else {
				let left = named_translation(members, &maps, &current, "eye_socket.L")?;
				let right = named_translation(members, &maps, &current, "eye_socket.R")?;
				(left + right) * 0.5
			};
			let sight = firearm_landmark_local(
				user.held,
				gun_members,
				&maps,
				&current,
				"sight_camera_socket",
			)?;
			let anchor = first_person_sight_anchor(eyes, rotation, user.settings.sight_camera_back);
			Some(held.root_translation_for(anchor, rotation, sight))
		};
		let translation = if let Some(root) = look.first_person.then(first_person).flatten() {
			root
		} else if let Some(actor) = wearer {
			let Ok(model) = current.compute_global_transform(actor) else { continue };
			let Ok(body) = kin.get(actor) else { continue };
			// The authored mesh fits one bind-space unit. A tall traveler's
			// wrists can be metres apart in the world. Scale the whole gun
			// once, before pinning the sockets. First-person optics above
			// retain their authored angular size.
			held.scale *= carry_scale(model, body.firearm_scale());
			let socket =
				|name| firearm_landmark_local(user.held, gun_members, &maps, &current, name);
			let (Some(trigger), Some(support)) =
				(socket("trigger_point"), socket(user.settings.grip_socket))
			else {
				continue;
			};
			held.root_translation_for(
				model.transform_point(body.weapon_anchor()),
				rotation,
				trigger.lerp(support, 0.55),
			)
		} else {
			let Some((right_origin, right_length)) = arm_measure(members, &maps, &current, "R")
			else {
				continue;
			};
			let Some((left_origin, _left_length)) = arm_measure(members, &maps, &current, "L")
			else {
				continue;
			};
			let Some(stock_local) =
				firearm_landmark_local(user.held, gun_members, &maps, &current, "stock")
			else {
				continue;
			};

			let anchor = right_shoulder_anchor(
				left_origin,
				right_origin,
				facing,
				right_length,
				&user.settings,
			);
			held.root_translation_for(anchor, rotation, stock_local)
		};
		drop(current);
		let mut guns = transforms.p1();
		let Ok((mut transform, _)) = guns.get_mut(user.held) else {
			continue;
		};
		*transform = Transform { translation, rotation, scale: Vec3::splat(held.scale) };
		trace!("posed {:?} at {:?}", user.held, *transform);
	}
}

fn arm_measure(
	members: &CharacterMembers,
	maps: &Query<&BoneMap, Without<HeldFirearm>>,
	transforms: &TransformHelper,
	suffix: &str,
) -> Option<(Vec3, f32)> {
	let humerus = named_translation(members, maps, transforms, &format!("humerus.{suffix}"))?;
	let forearm = named_translation(members, maps, transforms, &format!("forearm.{suffix}"))?;
	Some((humerus, humerus.distance(forearm) * 2.0))
}

fn firearm_landmark_local(
	root: Entity,
	members: &FirearmMembers,
	maps: &Query<&BoneMap, Without<HeldFirearm>>,
	transforms: &TransformHelper,
	name: &str,
) -> Option<Vec3> {
	let root = transforms.compute_global_transform(root).ok()?;
	let world = named_translation_from(members.iter(), maps, transforms, name)?;
	Some(root.affine().inverse().transform_point3(world))
}

fn named_translation(
	members: &CharacterMembers,
	maps: &Query<&BoneMap, Without<HeldFirearm>>,
	transforms: &TransformHelper,
	name: &str,
) -> Option<Vec3> {
	named_translation_from(members.iter(), maps, transforms, name)
}

fn named_translation_from(
	members: impl Iterator<Item = Entity>,
	maps: &Query<&BoneMap, Without<HeldFirearm>>,
	transforms: &TransformHelper,
	name: &str,
) -> Option<Vec3> {
	for member in members {
		let Ok(map) = maps.get(member) else {
			continue;
		};
		let Some(&entity) = map.by_name.get(name) else {
			continue;
		};
		if let Ok(global) = transforms.compute_global_transform(entity) {
			return Some(global.translation());
		}
	}
	None
}

#[cfg(test)]
mod tests {
	use super::*;

	fn settings() -> FirearmUserSettings {
		FirearmUserSettings::default()
	}

	#[test]
	fn facing_plus_x_sends_bore_plus_x() {
		let q = gun_aim_rotation_for(Vec3::X, Vec3::X, 0.0, false, settings().aim_yaw_limit);
		assert!((q * Vec3::Z - Vec3::X).length() < 1e-4, "bore {}", q * Vec3::Z);
	}

	#[test]
	fn look_beyond_limit_clamps() {
		let limit = settings().aim_yaw_limit;
		let yaw = clamped_aim_yaw(Vec3::Z, Vec3::X, limit);
		assert!((yaw - limit).abs() < 1e-4, "{yaw}");
	}

	#[test]
	fn first_person_gun_tracks_look_past_body_cone() {
		let look = Vec3::X;
		let q = gun_aim_rotation_for(Vec3::Z, look, 0.0, true, settings().aim_yaw_limit);
		assert!((q * Vec3::Z - look).length() < 1e-4, "bore {}", q * Vec3::Z);
	}

	#[test]
	fn terrain_tilt_does_not_replace_explicit_heading() {
		let visual = Transform::from_rotation(
			Quat::from_rotation_y(0.8) * Quat::from_rotation_x(-0.55) * Quat::from_rotation_z(0.35),
		);
		let mut heading = CharacterHeading(Vec3::X);
		let facing = heading.resolve(&visual);
		let q = gun_aim_rotation_for(facing, Vec3::X, 0.0, false, settings().aim_yaw_limit);
		assert!((facing - Vec3::X).length() < 1e-5);
		assert!((q * Vec3::Z - Vec3::X).length() < 1e-4);
	}

	#[test]
	fn positive_player_pitch_sends_bore_up() {
		let q = gun_aim_rotation_for(Vec3::NEG_Z, Vec3::NEG_Z, 0.25, true, std::f32::consts::PI);
		let bore = q * Vec3::Z;
		assert!(bore.y > 0.2, "{bore}");
		assert!(bore.z < -0.9, "{bore}");
	}

	#[test]
	fn negative_player_pitch_sends_bore_down() {
		let q = gun_aim_rotation_for(Vec3::NEG_Z, Vec3::NEG_Z, -0.25, true, std::f32::consts::PI);
		let bore = q * Vec3::Z;
		assert!(bore.y < -0.2, "{bore}");
		assert!(bore.z < -0.9, "{bore}");
	}

	#[test]
	fn default_hold_without_an_inventory_uses_a_complete_relic() {
		let mut app = App::new();
		app.add_plugins((
			MinimalPlugins,
			AssetPlugin::default(),
			bevy::scene::ScenePlugin,
			characters::RigPlugin,
		));
		let world = app.world_mut();
		let user = world.spawn_empty().id();
		spawn_held_firearm(&mut world.commands(), user);
		world.flush();
		let mut paths = world
			.query::<&firearms::PartNode>()
			.iter(world)
			.map(|part| part.scene.path.to_string())
			.collect::<Vec<_>>();
		paths.sort();
		assert_eq!(
			paths,
			[
				"items/guns/relics/Redstart-barrel.glb",
				"items/guns/relics/Redstart-body.glb",
				"items/guns/relics/Redstart-open.glb",
			]
		);
	}

	#[test]
	fn held_tern_sockets_all_mesh_hosts_without_a_lod_drain() {
		use character_items::{firearm::Finish, FirearmMesh, FirearmSpec};
		use firearms::{FirearmPartSlot, PartNode, RigNode, SocketRefApplied};

		let mut app = App::new();
		app.add_plugins((
			MinimalPlugins,
			AssetPlugin::default(),
			bevy::scene::ScenePlugin,
			characters::RigPlugin,
		));
		let world = app.world_mut();
		let user = world.spawn_empty().id();
		let mut spec = FirearmSpec::from_mesh(FirearmMesh::Bullpup);
		spec.finish = Finish::Tern;
		let held = spawn_held_kit(
			&mut world.commands(),
			user,
			settings(),
			crate::GeneratedFirearm::from_spec(spec),
			LiveWeapon::default(),
		);
		world.flush();
		let receiver = world.query_filtered::<Entity, With<RigNode>>().single(world).unwrap();
		assert_eq!(world.get::<ChildOf>(receiver).unwrap().parent(), held);
		// Stand in for the named bones arriving from the receiver GLB.
		for &bone in firearms::RECEIVER_LANDMARKS {
			world.spawn((ChildOf(receiver), Name::new(bone), Transform::IDENTITY));
		}
		app.update();
		let world = app.world_mut();
		let parts = world
			.query::<(&PartNode, &ChildOf, &Visibility, &SocketRefApplied)>()
			.iter(world)
			.collect::<Vec<_>>();
		assert_eq!(parts.len(), 3);
		for slot in [FirearmPartSlot::Body, FirearmPartSlot::Barrel, FirearmPartSlot::Sight] {
			let (node, parent, visibility, _) =
				parts.iter().find(|(node, ..)| node.slot == slot).unwrap();
			assert_eq!(**visibility, Visibility::Inherited);
			assert!(!node.scene.path.is_empty());
			let bone = world.get::<Name>(parent.parent()).unwrap();
			assert_eq!(Some(bone.as_str()), slot.socket_bone());
		}
	}

	#[test]
	fn world_carry_accounts_for_stature_as_well_as_width() {
		let height = |s| GlobalTransform::from_scale(Vec3::splat(s));
		assert_eq!(carry_scale(height(1.9), 1.), 1.);
		assert_eq!(carry_scale(height(3.8), 1.25), 2.5);
		assert_eq!(carry_scale(height(5.), 1.5), 2.6);
	}

	#[test]
	fn steep_aim_keeps_the_sight_ahead_of_the_eyes_and_on_the_bore() {
		let eyes = Vec3::new(2., 1.5, -1.);
		let back = settings().sight_camera_back;
		let held = HeldFirearm { scale: 0.27 };
		let socket = Vec3::Y * 0.5;
		for pitch in [-1.35, 0., 1.35] {
			let rotation = gun_aim_rotation_for(Vec3::X, Vec3::X, pitch, true, 0.);
			let forward = rotation * Vec3::Z;
			let target = first_person_sight_anchor(eyes, rotation, back);
			let root = held.root_translation_for(target, rotation, socket);
			let sight = root + rotation * (socket * held.scale);
			let camera = sight - forward * back;
			assert!((sight - target).length() < 1e-5);
			assert!((camera - eyes).dot(forward) > 0.08);
			assert!((camera - eyes).length() < 0.2);
			assert!((sight - camera).normalize().dot(forward) > 0.999);
		}
	}

	#[test]
	fn root_translation_pins_stock_socket() {
		let held = HeldFirearm { scale: 0.25 };
		let anchor = Vec3::new(0.3, 1.7, 0.2);
		let rotation = Quat::from_euler(EulerRot::YXZ, 0.4, -0.2, 0.0);
		let socket = Vec3::new(-0.1, 0.0, -0.5);
		let root = held.root_translation_for(anchor, rotation, socket);
		let pinned = root + rotation * (socket * held.scale);
		assert!((pinned - anchor).length() < 1e-5, "{pinned} vs {anchor}");
	}

	#[test]
	fn held_scale_shrinks_meter_kit() {
		let bounds = Aabb3d::from_min_max(Vec3::new(-0.5, -0.5, -2.2), Vec3::new(0.5, 1.4, 0.5));
		let held_length = settings().held_length;
		let scale = held_scale_from_bounds(bounds, held_length);
		assert!(scale < 0.5, "{scale}");
		assert!((scale * 2.7 - held_length).abs() < 0.05, "{scale}");
	}
}
