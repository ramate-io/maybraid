//! Paired relics. Local +Z points forward and +X is the wearer's left.
//! The same grip transforms drive both the hand overlay and physical reach.
use crate::FisticuffsUser;
use bevy::prelude::*;
use characters::{kin::KinAnimated, CharacterRoot};
use damage::{Downed, Health};
use maybraid_character_controller::{ActorControlStatus, RoutedActorControl};
use maybraid_equipment::EquippedItemHandler;
use player::PlayerUse;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Relic {
	Sickle,
	Spire,
}

pub(crate) const PAIR: [Relic; 2] = [Relic::Sickle, Relic::Spire];

impl Relic {
	pub(crate) fn length(self) -> f32 {
		match self {
			Self::Sickle => 0.98,
			Self::Spire => 1.26,
		}
	}
	pub(crate) fn name(self) -> &'static str {
		match self {
			Self::Sickle => "Ochre Moon",
			Self::Spire => "Tideglass",
		}
	}
}

/// Stick angle selects a point on the upright rim. Radius is polar angle
/// measured from straight ahead. Preserve the roll at the pole.
fn grip(stick: Vec2, side: f32, roll: &mut f32) -> Transform {
	let radius = stick.length().min(1.);
	if radius > 0.01 {
		*roll = stick.x.atan2(stick.y);
	}
	let tilt = (1. - radius) * std::f32::consts::FRAC_PI_2;
	let rotation = Quat::from_rotation_z(*roll) * Quat::from_rotation_x(tilt);
	let translation = Vec3::new(
		side * 0.103 - stick.x * 0.047,
		0.558 + stick.y * 0.058,
		0.153 + 0.046 * (1. - radius) + side * 0.013,
	);
	Transform::from_translation(translation).with_rotation(rotation)
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Guard {
	pub history: crate::contact::History,
	roll: [f32; 2],
	/// Character root space, left first. None immediately retires both weapons.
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
	)>,
	visuals: Query<&Children, With<CharacterRoot>>,
	mut models: Query<(&Transform, &mut KinAnimated)>,
) {
	for (mut user, control, status, handler, busy, down, hp, children) in &mut users {
		let active = handler.is_some_and(|h| h.is_fisticuffs())
			&& !busy && !down
			&& !hp.is_some_and(|h| h.is_dead());
		let sample = control.and_then(|f| f.payload()).and_then(|s| s.paired_sticks());
		let guard = &mut user.guard;
		if !active || (sample.is_none() && !status.is_some_and(|s| s.is_frozen())) {
			if guard.hands.is_some() {
				*guard = default();
			}
			continue;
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
		if let Some([left, right]) = sample {
			let sockets =
				[grip(left, 1., &mut guard.roll[0]), grip(right, -1., &mut guard.roll[1])];
			guard.hands = Some(sockets.map(|mut s| {
				s.translation = frame.transform_point(s.translation);
				s
			}));
		}
		if let (Some((_, kin)), Some(hands)) = (&mut model, guard.hands) {
			let [left, right] = hands.map(|mut s| {
				s.translation = frame.compute_affine().inverse().transform_point3(s.translation);
				s
			});
			kin.wield(left, right);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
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
