//! Retarget the published V0 working pose (including item overlays) to Kin's
//! model-space pivots. Only the palette moves, all vertices stay on the GPU.

use bevy::prelude::*;
use character_rigs::{
	authoring::{BoneId, PoseBuffer, RigBinding},
	rigs::{humanoid_v0::HumanoidV0Rig, quadruped_v0::QuadrupedV0Rig},
};

use super::gpu::JOINTS;
use crate::{AnimMailbox, ConceptSpecies, ConceptSpeciesFamily};

pub(super) fn still(
	pivots: &[Vec3; JOINTS],
	clip: crate::AnimClip,
	progress: f32,
) -> [Mat4; JOINTS] {
	let rig = character_motion::mailbox::humanoid_still(clip, progress);
	let mut palette = Palette { pivots, joints: [Mat4::IDENTITY; JOINTS] };
	palette.biped(Mat4::IDENTITY, &rig, false);
	palette.joints
}

pub(super) fn skin(
	species: ConceptSpecies,
	pivots: &[Vec3; JOINTS],
	mailbox: &AnimMailbox,
	rig: Option<&HumanoidV0Rig>,
	quad: Option<&QuadrupedV0Rig>,
	height: f32,
) -> [Mat4; JOINTS] {
	let mut palette = Palette { pivots, joints: [Mat4::IDENTITY; JOINTS] };
	if !mailbox.posed || height <= 0. {
		return palette.joints;
	}
	let offset = mailbox.displayed_offset.0;
	let mut base = Mat4::from_scale_rotation_translation(offset.scale, offset.rotation, Vec3::ZERO);
	base.w_axis =
		(pivots[0] + offset.translation / height - base.transform_vector3(pivots[0])).extend(1.);
	if let Some(rig) = rig {
		palette.biped(base, rig, species.family() == ConceptSpeciesFamily::Bird);
	} else if let Some(rig) = quad {
		palette.quadruped(base, rig);
	}
	palette.joints
}

/// V0 composes each channel in parent space, posed = delta * effective_rest.
/// Remove the imported bind before interpreting the mirrored swing and flex axes.
fn delta<'a>(binding: &'a RigBinding, pose: &'a PoseBuffer) -> impl Fn(BoneId) -> Quat + 'a {
	move |id| pose.rotation(id) * binding.effective_rest.rotation(id).inverse()
}

struct Palette<'a> {
	pivots: &'a [Vec3; JOINTS],
	joints: [Mat4; JOINTS],
}

impl Palette<'_> {
	/// Bind and posed positions coincide at the hinge in the parent's frame.
	fn rotate(&mut self, joint: usize, parent: Mat4, rotation: Quat) -> Mat4 {
		let at = self.pivots[joint];
		let local = Mat4::from_rotation_translation(rotation, at - rotation * at);
		self.joints[joint] = parent * local;
		self.joints[joint]
	}

	fn biped(&mut self, base: Mat4, rig: &HumanoidV0Rig, bird: bool) {
		// V0 definitions are shared. Resolve names once per skeleton family.
		static IDS: std::sync::OnceLock<[BoneId; 18]> = std::sync::OnceLock::new();
		let &[pelvis_l, pelvis_r, root, lumbar, midback, upper_back, lower_neck, upper_neck, femur_r, shin_r, shoulder_r, humerus_r, forearm_r, femur_l, shin_l, shoulder_l, humerus_l, forearm_l] =
			IDS.get_or_init(|| {
				[
					"pelvis.L",
					"pelvis.R",
					"root",
					"lumbar",
					"midback",
					"upper_back",
					"lower_neck",
					"upper_neck",
					"femur.R",
					"shin.R",
					"shoulder.R",
					"humerus.R",
					"forearm.R",
					"femur.L",
					"shin.L",
					"shoulder.L",
					"humerus.L",
					"forearm.L",
				]
				.map(|name| rig.binding.definition.id(name).expect("named V0 bone"))
			});
		let q = delta(&rig.binding, &rig.pose);
		// The pelvis bones are siblings of the spine root. Lean belongs to
		// the trunk, not the planted feet.
		let hips = q(pelvis_l).slerp(q(pelvis_r), 0.5);
		let pelvis = self.rotate(0, base, hips);
		let spine = q(root) * q(lumbar) * q(midback) * q(upper_back);
		let chest = self.rotate(1, base, spine);
		let neck = self.rotate(18, chest, q(lower_neck));
		let head = self.rotate(2, neck, q(upper_neck));

		let mut stride = 0.;
		let mut lift = 0.;
		for (id, side, hip, thigh, shin, shoulder, upper, lower) in [
			(3, -1., pelvis_r, femur_r, shin_r, shoulder_r, humerus_r, forearm_r),
			(6, 1., pelvis_l, femur_l, shin_l, shoulder_l, humerus_l, forearm_l),
		] {
			let femur = q(thigh).to_scaled_axis();
			let swing = side * femur.y;
			let flex = side * q(shin).to_scaled_axis().z;
			stride += side * swing;
			lift += flex;
			// The bird's visible lower joint is a reverse-bending hock.
			let reach = swing.abs().min(1.);
			let bend = if bird { -0.45 * flex } else { ((1.56 - 0.7 * reach) * flex).min(2.15) };
			let swing = if bird { 0.78 * swing } else { swing * (1.55 - 0.65 * reach) };
			let lateral = Quat::from_rotation_z(side * femur.x);
			self.leg(id, base, q(hip) * lateral, swing, bend);

			let direction = rig.pose.rotation(shoulder) * rig.pose.rotation(upper) * Vec3::Y;
			let shoulder = q(shoulder);
			let (sweep, _, hang) = q(upper).to_euler(EulerRot::YXZ);
			let elbow = side * q(lower).to_scaled_axis().z;
			let arm = id + 6;
			if bird {
				// The stock T-pose spreads both wings. Kin folds them against
				// the body. Remap shoulder sweep to elevation around +Z.
				let open = (1. + side * hang / 0.85).clamp(0., 1.);
				let beat = side * shoulder.to_scaled_axis().y - 0.35;
				let out = Vec3::new(side, 1.8 * beat, -0.32).normalize();
				let folded = (self.pivots[arm + 1] - self.pivots[arm]).normalize_or(out);
				let spread = Quat::from_rotation_arc(folded, out);
				let wing = self.rotate(arm, chest, Quat::IDENTITY.slerp(spread, open));
				let tip = Quat::from_rotation_z(side * elbow * open);
				self.joints[arm + 2] = self.rotate(arm + 1, wing, tip);
			} else {
				// Kin's elbows are sculpted bent. Apply movement relative to
				// the stock idle hang, and keep the staff upright in the hand.
				let raise = side * (1.2 + side * hang).clamp(-0.25, 0.9);
				let swing = Quat::from_rotation_x(side * sweep);
				let mut arm_motion = shoulder * swing * Quat::from_rotation_z(0.48 * raise);
				// Aim the free arm along the actual authored upper arm on high gestures.
				let reach =
					if side > 0. { ((direction.y + 0.48) / 0.65).clamp(0., 1.) } else { 0. };
				if reach > 0. {
					let axis = (self.pivots[arm + 1] - self.pivots[arm]).normalize_or(Vec3::NEG_Y);
					let aim = Quat::from_rotation_arc(axis, direction.normalize_or(axis));
					arm_motion = arm_motion.slerp(aim, reach);
				}
				let upper = self.rotate(arm, chest, arm_motion);
				let flex = Quat::from_rotation_x(0.38 * (elbow + 0.32))
					* Quat::from_rotation_z(-1.1 * reach);
				let lower = self.rotate(arm + 1, upper, flex);
				self.rotate(arm + 2, lower, (arm_motion * flex).inverse());
			}
		}
		let sway = stride * 0.17;
		let trail = lift * 0.15;
		self.rotate(15, chest, Quat::from_rotation_z(sway) * Quat::from_rotation_x(trail));
		self.rotate(16, pelvis, Quat::from_rotation_y(sway) * Quat::from_rotation_x(trail));
		self.rotate(
			17,
			head,
			Quat::from_rotation_z(-sway * 0.6) * Quat::from_rotation_x(trail * 0.45),
		);
		// At full extension, the shorter Kin legs would otherwise lift
		// both soles clear of the floor. Leave jumps and flips alone.
		if base == Mat4::IDENTITY && stride.abs() > 0.001 {
			let sole = |id: usize| {
				let ankle = self.pivots[id];
				self.joints[id].transform_point3(ankle).y - ankle.y
			};
			let drop = sole(5).min(sole(8)).clamp(-0.03, 0.06) * stride.abs().min(1.);
			for joint in &mut self.joints {
				joint.w_axis.y -= drop;
			}
		}
	}

	fn quadruped(&mut self, base: Mat4, rig: &QuadrupedV0Rig) {
		// V0 definitions are shared. Resolve names once per skeleton family.
		static IDS: std::sync::OnceLock<[BoneId; 16]> = std::sync::OnceLock::new();
		let &[lumbar, back_ridge, upper_back, neck, hip_r, posterior_thigh_r, posterior_shin_r, hip_l, posterior_thigh_l, posterior_shin_l, shoulder_r, anterior_thigh_r, anterior_shin_r, shoulder_l, anterior_thigh_l, anterior_shin_l] =
			IDS.get_or_init(|| {
				[
					"lumbar",
					"back_ridge",
					"upper_back",
					"neck",
					"hip.R",
					"posterior_thigh.R",
					"posterior_shin.R",
					"hip.L",
					"posterior_thigh.L",
					"posterior_shin.L",
					"shoulder.R",
					"anterior_thigh.R",
					"anterior_shin.R",
					"shoulder.L",
					"anterior_thigh.L",
					"anterior_shin.L",
				]
				.map(|name| rig.binding.definition.id(name).expect("named V0 bone"))
			});
		let q = delta(&rig.binding, &rig.pose);
		let pelvis = self.rotate(0, base, q(lumbar));
		let chest = self.rotate(1, base, q(back_ridge) * q(upper_back));
		// The anterior mid-back bind exchanges Y and Z and reverses X.
		let neck = q(neck).to_scaled_axis();
		let nod = Quat::from_scaled_axis(Vec3::new(-neck.x, neck.z, neck.y));
		let jaw = self.rotate(18, chest, nod);
		self.rotate(2, jaw, Quat::IDENTITY.slerp(nod, 0.35));

		let mut sway = 0.;
		let mut lift = 0.;
		for (id, side, parent, joint, thigh, shin) in [
			(3, -1., pelvis, hip_r, posterior_thigh_r, posterior_shin_r),
			(6, 1., pelvis, hip_l, posterior_thigh_l, posterior_shin_l),
			(9, -1., chest, shoulder_r, anterior_thigh_r, anterior_shin_r),
			(12, 1., chest, shoulder_l, anterior_thigh_l, anterior_shin_l),
		] {
			let swing = side * q(thigh).to_scaled_axis().y;
			let flex = side * q(shin).to_scaled_axis().z;
			// The swept-back Kin hock has a much shorter lower segment
			// than the V0 template and starts in a flexed stance.
			let bend = if id < 9 { -0.45 * flex } else { 0.64 * flex };
			let swing = 0.78 * swing;
			self.leg(id, parent, q(joint), swing, bend);
			sway += side * swing;
			lift += flex;
		}
		let tail = Quat::from_rotation_y(sway * 0.28) * Quat::from_rotation_x(lift * 0.08);
		self.rotate(16, pelvis, tail);
	}

	fn leg(&mut self, id: usize, parent: Mat4, hip: Quat, swing: f32, bend: f32) {
		// Share the fold across the two links to bring the knee forward
		// during recovery and keep the stance foot close to level.
		let pitch = 0.7 * swing - 0.38 * bend;
		let thigh = self.rotate(id, parent, hip * Quat::from_rotation_x(pitch));
		let shin = self.rotate(id + 1, thigh, Quat::from_rotation_x(bend));
		self.rotate(id + 2, shin, Quat::from_rotation_x(-0.8 * (pitch + bend)));
	}
}

/// Turn around the animated waist. The mantle rides the shoulders while
/// the neck counters most of the turn to keep the eyes on the opponent.
fn turn_chest(m: &mut [Mat4; JOINTS], p: &[Vec3; JOINTS], chest: Quat) {
	let around = |at: Vec3, q: Quat| Mat4::from_rotation_translation(q, at - q * at);
	let turn = around(m[1].transform_point3(p[1]), chest);
	let counter =
		around(m[18].transform_point3(p[18]), chest.inverse().slerp(Quat::IDENTITY, 0.19));
	for id in [1, 15] {
		m[id] = turn * m[id];
	}
	let follow = turn * counter;
	for id in [18, 2, 17] {
		m[id] = follow * m[id];
	}
}

/// Two-bone reach in Kin bind space, rooted on the animated chest.
/// Rotate the sculpted segments from their own rest vectors, since
/// the source rig's arms have different lengths and elbow angles.
pub(super) fn aim_hands(
	m: &mut [Mat4; JOINTS],
	p: &[Vec3; JOINTS],
	targets: [Transform; 2],
	chest: Option<Quat>,
) {
	if let Some(q) = chest {
		turn_chest(m, p, q);
	}
	for (i, side, target) in [(9, -1., targets[0]), (12, 1., targets[1])] {
		let shoulder = m[1].transform_point3(p[i]);
		let axis = target.translation - shoulder;
		let Some(dir) = axis.try_normalize() else { continue };
		let upper = p[i + 1] - p[i];
		let lower = p[i + 2] - p[i + 1];
		let (a, b) = (upper.length(), lower.length());
		if a < 1e-5 || b < 1e-5 {
			continue;
		}
		// During a reversal the wrist can arrive before the chest. Let
		// the clavicle slide the last few centimetres instead of locking
		// the elbow or stretching either arm segment.
		let reach = axis.length();
		let limit = if chest.is_some() { 0.12 } else { 0.05 };
		let glide = (reach - 0.94 * (a + b)).clamp(0., limit * (a + b));
		let shoulder = shoulder + dir * glide;
		let distance = (reach - glide).clamp((a - b).abs() + 1e-6, a + b - 1e-6);
		let along = (a * a - b * b + distance * distance) / (2. * distance);
		// Flare the striking elbow as the arm rises. Keep the pole
		// behind the arm so it cannot flip on a low outward cut.
		let pole = if chest.is_some() {
			let high = (dir.y + 0.35).clamp(0., 1.);
			Vec3::new(side * (0.64 + 0.85 * high), -1. + high * 0.64, -0.72)
		} else {
			Vec3::new(side * 0.68, -1., -0.3)
		};
		let bend = (pole - dir * pole.dot(dir)).normalize_or(dir.any_orthonormal_vector());
		let elbow = shoulder + dir * along + bend * (a * a - along * along).max(0.).sqrt();
		let hand = shoulder + dir * distance;
		for (j, from, to, rest) in [(i, shoulder, elbow, upper), (i + 1, elbow, hand, lower)] {
			let rot = Quat::from_rotation_arc(rest.normalize(), (to - from).normalize_or(dir));
			m[j] = Mat4::from_rotation_translation(rot, from - rot * p[j]);
		}
		let rot = target.rotation;
		m[i + 2] = Mat4::from_rotation_translation(rot, hand - rot * p[i + 2]);
	}
}

#[cfg(test)]
fn arm_pivots() -> [Vec3; JOINTS] {
	let mut p = [Vec3::ZERO; JOINTS];
	p[9..15].copy_from_slice(&[
		Vec3::new(-0.088, 0.59, 0.),
		Vec3::new(-0.182, 0.463, 0.043),
		Vec3::new(-0.203, 0.56, 0.09),
		Vec3::new(0.09, 0.585, 0.),
		Vec3::new(0.19, 0.456, 0.),
		Vec3::new(0.129, 0.43, 0.06),
	]);
	p[1] = Vec3::Y * 0.49;
	p[18] = Vec3::Y * 0.628;
	p
}

#[test]
fn melee_turn_keeps_the_feet_planted_and_the_eyes_forward() {
	let p = arm_pivots();
	let base = Mat4::from_translation(Vec3::Y * 0.012);
	let mut m = [base; JOINTS];
	let sockets =
		[Transform::from_xyz(-0.106, 0.555, 0.247), Transform::from_xyz(0.269, 0.555, 0.086)];
	let chest = Quat::from_euler(EulerRot::YXZ, 0.55, 0.21, -0.09);
	aim_hands(&mut m, &p, sockets, Some(chest));
	for j in [0, 3, 4, 5, 6, 7, 8, 16] {
		assert_eq!(m[j], base);
	}
	assert!(m[1].transform_point3(p[1]).abs_diff_eq(base.transform_point3(p[1]), 1e-5));
	assert!(m[1].transform_point3(p[9]).z > 0.05);
	assert_eq!(m[15], m[1]);
	assert!(m[18].transform_point3(p[18]).abs_diff_eq(m[1].transform_point3(p[18]), 1e-5));
	assert!(m[2].transform_vector3(Vec3::Z).angle_between(Vec3::Z) < 0.14);
	assert_eq!(m[17], m[2]);
	for (i, socket) in [9, 12].into_iter().zip(sockets) {
		for j in i..i + 2 {
			assert!(m[j]
				.transform_point3(p[j + 1])
				.abs_diff_eq(m[j + 1].transform_point3(p[j + 1]), 1e-5));
		}
		assert!(m[i + 2].transform_point3(p[i + 2]).abs_diff_eq(socket.translation, 1e-5));
	}
}

#[test]
fn gun_reach_preserves_elbows_and_places_both_hands_on_sockets() {
	let p = arm_pivots();
	for pitch in [-0.41, 0., 0.52] {
		let mut m = [Mat4::IDENTITY; JOINTS];
		m[1] = Mat4::from_translation(Vec3::Y * 0.014);
		let trigger = Vec3::new(-0.02, 0.56, 0.10);
		let grip = trigger + Quat::from_rotation_x(pitch) * Vec3::Z * 0.10;
		let sockets = [
			Transform::from_translation(trigger).with_rotation(Quat::from_rotation_x(pitch)),
			Transform::from_translation(grip).with_rotation(Quat::from_rotation_z(1.2)),
		];
		aim_hands(&mut m, &p, sockets, None);
		for (j, socket) in [11, 14].into_iter().zip(sockets) {
			assert!(m[j].transform_vector3(Vec3::Y).abs_diff_eq(socket.rotation * Vec3::Y, 1e-5));
		}
		for (i, target) in [(9, trigger), (12, grip)] {
			for j in i..i + 2 {
				assert!(
					m[j].transform_point3(p[j + 1]).distance(m[j + 1].transform_point3(p[j + 1]))
						< 1e-5
				);
			}
			assert!(m[i + 2].transform_point3(p[i + 2]).distance(target) < 1e-5);
		}
		aim_hands(&mut m, &p, [Transform::from_translation(Vec3::splat(50.)); 2], None);
		assert!(m.iter().all(|v| v.is_finite()));
		assert!(m[14].transform_point3(p[14]).distance(m[1].transform_point3(p[12])) < 0.27);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::AnimClip;
	use character_rigs::{
		authoring::{HumanoidPose, QuadrupedPose},
		Side,
	};

	fn mailbox() -> AnimMailbox {
		let mut mailbox = AnimMailbox::new(Transform::IDENTITY);
		mailbox.posed = true;
		mailbox
	}

	#[test]
	fn run_keeps_the_knee_connected_and_lifts_the_recovering_foot() {
		let mut rig = HumanoidV0Rig::for_clip_test();
		let AnimClip::Run(run) = AnimClip::run() else { unreachable!() };
		rig.write_pose(&run.sample_pose(0.60));
		let mut p = [Vec3::ZERO; JOINTS];
		for (id, x) in [(3, -0.07), (6, 0.07)] {
			p[id] = Vec3::new(x, 0.42, 0.);
			p[id + 1] = Vec3::new(x, 0.22, 0.);
			p[id + 2] = Vec3::new(x, 0.04, 0.);
		}
		let m = skin(ConceptSpecies::Braidman, &p, &mailbox(), Some(&rig), None, 2.);
		let knee = m[6].transform_point3(p[7]);
		assert!(knee.distance(m[7].transform_point3(p[7])) < 1e-5);
		assert!(m[8].transform_point3(p[8]).y > m[5].transform_point3(p[5]).y + 0.06);
		assert_ne!(m[15], m[1]);
		assert!(m.iter().all(Mat4::is_finite));
	}

	#[test]
	fn front_and_hind_legs_fold_in_opposite_directions() {
		let mut rig = QuadrupedV0Rig::for_clip_test();
		let mut pose = QuadrupedPose::default();
		pose.hind_mut(Side::Left).hinge = 1.;
		pose.front_mut(Side::Left).hinge = 1.;
		rig.write_pose(&pose);
		let p = [Vec3::ZERO; JOINTS];
		let m = skin(ConceptSpecies::Hars, &p, &mailbox(), None, Some(&rig), 2.);
		assert!(m[7].transform_vector3(Vec3::NEG_Y).z > 0.2);
		assert!(m[13].transform_vector3(Vec3::NEG_Y).z < -0.2);
		assert_ne!(m[16], m[0]);
	}

	#[test]
	fn both_wings_lift_on_the_same_stroke() {
		let mut rig = HumanoidV0Rig::for_clip_test();
		let mut pose = HumanoidPose::default();
		let mut p = [Vec3::ZERO; JOINTS];
		for (id, side) in [(9, Side::Right), (12, Side::Left)] {
			pose.arm_mut(side).shoulder_forward = side.sign() * 0.75;
			p[id + 1] = Vec3::new(side.sign() * 0.06, -0.07, -0.09);
		}
		rig.write_pose(&pose);
		let m = skin(ConceptSpecies::Chupri, &p, &mailbox(), Some(&rig), None, 1.);
		let a = m[9].transform_point3(p[10]);
		let b = m[12].transform_point3(p[13]);
		assert!(a.y > 0.05 && (a.y - b.y).abs() < 1e-5);
		assert!(a.x < 0. && (a.x + b.x).abs() < 1e-5);
	}
}
