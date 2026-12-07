use bevy::prelude::*;
use character_rigs::authoring::QuadrupedPose;
use character_rigs::rigs::quadruped_v0::QuadrupedV0Rig;
use character_rigs::Side;

use crate::animations::EpiphantBray;
use crate::rigs::quadruped::apply::{apply_front_leg, apply_hind_leg, apply_neck_axes};
use crate::{Animation, ArmatureOffset, Effects, Progress};

impl Animation<QuadrupedV0Rig> for EpiphantBray {
	fn apply_for(&self, rig: &mut QuadrupedV0Rig, progress: f32) {
		let t = Progress(progress).clamp();
		let mut pose = QuadrupedPose::default();
		apply_neck_axes(&mut pose, self.neck_turn(t), 0.0, self.neck_nod(t));

		let tuck = EpiphantBray::forelimb_tuck(t);
		let brace = EpiphantBray::anticipation_weight(t) + EpiphantBray::landing_weight(t);
		for side in [Side::Left, Side::Right] {
			apply_front_leg(&mut pose, side, 0.0, 0.0, -0.48 * tuck, 1.02 * tuck + 0.15 * brace);
			apply_hind_leg(&mut pose, side, 0.0, 0.0, -0.14 * brace, 0.20 * brace);
		}
		rig.write_pose(&pose);
	}

	fn effects_for(&self, rig: &QuadrupedV0Rig, progress: f32) -> Effects {
		// In the Epiphant bind, the hind feet sit three quarter leg lengths
		// behind and one-and-a-quarter lengths below the armature origin.
		let leg = rig.segment_lengths.upper + rig.segment_lengths.lower;
		let rear_support = Vec3::new(0.0, -1.25 * leg, -0.75 * leg);
		let rotation = Quat::from_rotation_x(-0.62 * Self::rear_weight(progress));
		let compress =
			0.065 * leg * (Self::anticipation_weight(progress) + Self::landing_weight(progress));
		ArmatureOffset(
			Transform::from_translation(
				rear_support - rotation * rear_support - Vec3::Y * compress,
			)
			.with_rotation(rotation),
		)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::animations::SONIC_EMIT_NORM;
	use crate::rigs::quadruped::production_fixture::{point, rig as epiphant_rig};

	#[test]
	fn bray_rears_over_hind_support_and_plants_both_forefeet_at_emission() -> anyhow::Result<()> {
		let bray = EpiphantBray::default();
		let rest = epiphant_rig()?;
		let mut rig = epiphant_rig()?;
		let rear_fx = bray.apply(&mut rig, 0.378).0;
		let lift = |name| -> anyhow::Result<f32> {
			let foot = Vec3::Y * 0.5;
			Ok(rear_fx.transform_point(point(&rig, name, foot)?).y - point(&rest, name, foot)?.y)
		};
		assert!(lift("anterior_shin.L")? > 0.65);
		assert!(lift("anterior_shin.R")? > 0.65);
		assert!(lift("posterior_shin.L")?.abs() < 0.10);
		assert!(lift("posterior_shin.R")?.abs() < 0.10);

		let touchdown = bray.apply(&mut rig, SONIC_EMIT_NORM);
		assert!(touchdown.is_identity());
		for name in ["anterior_shin.L", "anterior_shin.R"] {
			let foot = Vec3::Y * 0.5;
			assert!(point(&rig, name, foot)?.distance(point(&rest, name, foot)?) < 1e-5);
		}
		Ok(())
	}
}
