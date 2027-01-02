//! Paired relics. Local +Z points forward and +X is the wearer's left.
//! The same grip transforms drive both the hand overlay and physical reach.
use crate::FisticuffsUser;
use bevy::prelude::*;
use character_items::BladeHands;
use characters::{kin::KinAnimated, CharacterRoot};
use damage::{Downed, Health};
use maybraid_character_controller::{ActorControlStatus, RoutedActorControl};
use maybraid_equipment::EquippedItemHandler;
use player::PlayerUse;

/// Stick angle selects a point on the upright rim. Radius is polar angle
/// measured from straight ahead. Preserve the roll at the pole.
fn grip(stick: Vec2, side: f32, roll: &mut f32) -> Transform {
	let radius = stick.length().min(1.);
	if radius > 0.01 {
		*roll = stick.x.atan2(stick.y);
	}
	let tilt = (1. - radius) * std::f32::consts::FRAC_PI_2;
	let rotation = Quat::from_rotation_z(*roll) * Quat::from_rotation_x(tilt);
	// A wide outside cut opens the arm. Shorten the inside arc and
	// stagger the grips in depth so a crossed guard clears both fists.
	let blade = rotation * Vec3::Y;
	let across = (-side * blade.x).max(0.);
	let translation = Vec3::new(
		side * (0.106 + 0.075 * across) + blade.x * 0.163,
		0.555 + blade.y * 0.157,
		0.122 + 0.112 * blade.z + 0.064 * across - side * 0.013 - 0.023 * (side * blade.x).max(0.),
	);
	Transform::from_translation(translation).with_rotation(rotation)
}

/// The leading shoulder follows a cut around the waist. Driving one
/// blade forward advances its shoulder, while a double thrust leans in.
fn chest_target(hands: [Transform; 2]) -> Quat {
	let [l, r] = hands.map(|hand| hand.rotation * Vec3::Y);
	let sweep = l.x + r.x;
	let yaw = (0.34 * sweep + 0.43 * (r.z - l.z)).clamp(-0.59, 0.59);
	let lean = 0.095 + 0.115 * (l.z + r.z) - 0.115 * (l.y + r.y);
	let roll = 0.205 * (l.y - r.y) - 0.075 * sweep;
	Quat::from_euler(EulerRot::YXZ, yaw, lean, roll)
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Guard {
	pub blades: BladeHands,
	pub history: crate::contact::History,
	roll: [f32; 2],
	chest: Quat,
	/// Carry is visual only. Only an active guard may sweep a damage volume.
	pub carry: Option<[Transform; 2]>,
	pub hands: Option<[Transform; 2]>,
}

pub(crate) fn pose(
	mut users: Query<(
		&mut FisticuffsUser,
		Option<&RoutedActorControl>,
		Option<&ActorControlStatus>,
		Option<&EquippedItemHandler>,
		Has<PlayerUse>,
		Has<Downed>,
		Option<&Health>,
		Option<&Children>,
		Option<&player::PlayerLook>,
	)>,
	visuals: Query<&Children, With<CharacterRoot>>,
	mut models: Query<(&Transform, &mut KinAnimated)>,
) {
	for (mut user, control, status, handler, busy, down, hp, children, look) in &mut users {
		let active = matches!(handler, Some(EquippedItemHandler::Melee(_)))
			&& !busy && !down
			&& !hp.is_some_and(|h| h.is_dead());
		let sample = control
			.and_then(|f| f.payload())
			.and_then(|s| Some((s.paired_sticks()?, s.delta().as_secs_f32())));
		let jab = user.state.is_busy();
		let guard = &mut user.guard;
		if !active || (jab && sample.is_none()) {
			if guard.hands.is_some() || guard.carry.is_some() {
				*guard = default();
			}
			continue;
		}
		let Some(EquippedItemHandler::Melee(blades)) = handler else { continue };
		if guard.blades != *blades {
			// A replacement must never inherit a partly wound swing.
			*guard = Guard { blades: *blades, ..default() };
		}
		let mut model = children
			.and_then(|kids| kids.iter().find_map(|id| visuals.get(id).ok()))
			.and_then(|kids| {
				kids.iter().find(|id| models.get(*id).is_ok_and(|(_, k)| k.has_gun_hands()))
			})
			.and_then(|id| models.get_mut(id).ok());
		let frame = model
			.as_ref()
			.map(|(tf, _)| **tf)
			.unwrap_or_else(|| Transform::from_xyz(0., -0.95, 0.).with_scale(Vec3::splat(1.9)));
		if sample.is_none() && !status.is_some_and(|s| s.is_frozen()) {
			*guard = Guard { blades: *blades, ..default() };
			if let Some((_, kin)) = &mut model {
				let occupied = blades.map(|b| b.is_some());
				let mut hands = kin.carry(occupied);
				if let Some(look) = look.filter(|l| l.first_person) {
					// A lowered tip disappears below the first-person frustum.
					// Raise only occupied hands at rest. LT still uses the same
					// world-space contact sweep and reach as third person.
					for (i, hand) in hands.iter_mut().enumerate() {
						if occupied[i] {
							let side = [1., -1.][i];
							let pitch = Quat::from_rotation_x(-look.pitch);
							let mut eye = kin.sight_origin();
							eye.z = 0.;
							let depth = kin.weapon_anchor().z.max(0.23);
							hand.translation =
								eye + pitch * Vec3::new(side * depth * 0.72, -depth * 0.53, depth);
							hand.rotation = pitch
								* Quat::from_rotation_x(0.72)
								* Quat::from_rotation_z(-side * 0.25);
						}
					}
				}
				kin.wield(hands[0], hands[1], Quat::IDENTITY);
				guard.carry = Some(hands.map(|mut s| {
					s.translation = frame.transform_point(s.translation);
					s
				}));
			}
			continue;
		}
		if let Some(([left, right], dt)) = sample {
			guard.carry = None;
			let sockets = std::array::from_fn(|i| {
				let side = [1., -1.][i];
				if blades[i].is_some() {
					grip([left, right][i], side, &mut guard.roll[i])
				} else {
					// Keep the empty hand close to the ribs, independent of stick travel.
					Transform::from_xyz(side * 0.135, 0.49, 0.117)
				}
			});
			// Hands track the sticks immediately. Give the heavier trunk a
			// short, frame-rate independent follow-through, even after a stop.
			let target = chest_target(sockets);
			guard.chest = if guard.hands.is_none() {
				target
			} else {
				guard.chest.slerp(target, 1. - (-16. * dt).exp())
			};
			guard.hands = Some(sockets.map(|mut s| {
				if let Some((_, kin)) = &model {
					s = kin.fit_blade(s);
				}
				s.translation = frame.transform_point(s.translation);
				s
			}));
		}
		if let (Some((_, kin)), Some(hands)) = (&mut model, guard.hands) {
			let [left, right] = hands.map(|mut s| {
				s.translation = frame.compute_affine().inverse().transform_point3(s.translation);
				s
			});
			kin.wield(left, right, guard.chest);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	fn pair(left: Vec2, right: Vec2) -> [Transform; 2] {
		[grip(left, 1., &mut 0.), grip(right, -1., &mut 0.)]
	}

	#[test]
	fn wide_cuts_lift_the_arm_and_turn_toward_the_leading_blade() {
		let open = pair(Vec2::NEG_X, Vec2::X);
		let cross = pair(Vec2::X, Vec2::NEG_X);
		assert!(open[0].translation.x - cross[0].translation.x > 0.22);
		assert!(cross[0].translation.distance(cross[1].translation) > 0.04);
		let high = pair(Vec2::Y, Vec2::NEG_Y);
		assert!(high[0].translation.y - high[1].translation.y > 0.29);
		assert!((chest_target(high) * Vec3::X).y > 0.3);
		for side in [-1., 1.] {
			let both = pair(Vec2::X * side, Vec2::X * side);
			assert!((chest_target(both) * Vec3::Z).x * side < -0.45);
		}
		let thrust = pair(Vec2::NEG_X, Vec2::ZERO);
		assert_eq!(thrust[0], open[0]);
		assert!(thrust[1].translation.z - open[1].translation.z > 0.11);
		assert!((chest_target(thrust) * Vec3::NEG_X).z > 0.5);
	}

	#[test]
	fn rim_is_upright_center_is_forward_half_throw_bisects() {
		let mut roll = 0.;
		for stick in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
			let dir = Vec3::new(-stick.x, stick.y, 0.);
			for (r, desired) in [(1., dir), (0.5, (dir + Vec3::Z).normalize()), (0., Vec3::Z)] {
				let hand = grip(stick * r, 1., &mut roll);
				assert!((hand.rotation * Vec3::Y).abs_diff_eq(desired, 1e-5));
			}
		}
	}
}
