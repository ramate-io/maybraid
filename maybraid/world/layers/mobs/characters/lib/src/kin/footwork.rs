//! Directional guard steps in normalized Kin space (+X left, +Z forward).
//! Movement owns the root. Carry the planted ankle through the inverse root
//! motion and swing the other foot toward the next support point.
use super::gpu::JOINTS;
use bevy::prelude::*;

const HOME: [Vec3; 2] = [Vec3::new(-0.148, 0., 0.069), Vec3::new(0.148, 0., -0.069)];

#[derive(Default)]
pub(super) struct Footwork {
	previous: Option<GlobalTransform>,
	feet: [Vec3; 2],
	swing: usize,
	moving: bool,
	progress: f32,
	weight: f32,
	load: Vec3,
}

impl Footwork {
	fn advance(&mut self, root: GlobalTransform, dt: f32) -> Vec3 {
		let Some(old) = self.previous.replace(root) else {
			self.feet = HOME;
			return Vec3::ZERO;
		};
		let change = root.affine().inverse() * old.affine();
		let travel = -Vec3::from(change.translation).with_y(0.);
		if dt > 0.12 || travel.length() > 0.25 || !travel.is_finite() {
			// Warps and long frame gaps are not giant steps.
			self.feet = HOME;
			self.progress = 0.;
			self.moving = false;
			return Vec3::ZERO;
		}
		if dt <= 0. {
			return Vec3::ZERO;
		}
		let velocity = travel / dt;
		let speed = velocity.length();
		let moving = speed >= 0.035;
		let starting = moving && !self.moving;
		self.moving = moving;
		for foot in &mut self.feet {
			*foot = change.transform_point3(*foot).with_y(0.);
		}
		if self.progress == 0. {
			let [a, b] = [0, 1].map(|i| self.feet[i].distance(HOME[i]));
			if !moving && a.max(b) < 0.018 {
				return Vec3::ZERO;
			}
			// Lead with the foot nearest the direction of travel. On
			// braking, bring the trailing foot back under the body.
			if starting {
				self.swing = usize::from(travel.dot(HOME[1]) > 0.);
			} else if !moving {
				self.swing = usize::from(b > a);
			}
		}
		// Shorter lateral steps keep the legs clear of each other.
		let stride = 0.29 - 0.065 * velocity.normalize_or_zero().x.abs();
		let duration = (stride / speed.max(0.1)).clamp(0.13, 0.25);
		let dt_phase = dt / duration;
		let remaining = 1. - self.progress;
		self.progress = (self.progress + dt_phase).min(1.);
		let i = self.swing;
		let lead = (velocity * (0.5 * duration)).clamp_length_max(0.15);
		let landing = HOME[i] + lead;
		// Retarget in flight so a stop or reversal lands within the stance.
		self.feet[i] = self.feet[i].lerp(landing, (dt_phase / remaining).min(1.));
		let arc = (std::f32::consts::PI * self.progress).sin().max(0.);
		self.feet[i].y = arc * (0.042 + 0.032 * speed.min(1.));
		for (foot, home) in self.feet.iter_mut().zip(HOME) {
			let side = home.x.signum();
			// Shorten extreme strides before the ankles can cross.
			foot.x = side * (foot.x * side).clamp(0.036, 0.248);
			foot.z = foot.z.clamp(-0.183, 0.183);
		}
		if self.progress >= 1. {
			self.swing = 1 - i;
			self.progress = 0.;
		}
		velocity.clamp_length_max(1.8)
	}

	pub(super) fn apply(
		&mut self,
		m: &mut [Mat4; JOINTS],
		p: &[Vec3; JOINTS],
		root: GlobalTransform,
		dt: f32,
		chest: Option<Quat>,
	) -> bool {
		self.weight =
			(self.weight + if chest.is_some() { dt / 0.16 } else { -dt / 0.18 }).clamp(0., 1.);
		if self.weight == 0. {
			return chest.is_some();
		}
		let velocity = self.advance(root, dt);
		let w = self.weight * self.weight * (3. - 2. * self.weight);
		let (yaw, lean, roll) = chest.unwrap_or_default().to_euler(EulerRot::YXZ);
		let support = (self.feet[0].y - self.feet[1].y) / 0.074;
		let drive = velocity.length().min(1.);
		// Load the far leg on a cut, then bias the weight toward the
		// planted leg as a foot rises. The belt turns less than the chest.
		let shift = Vec3::new(
			(0.065 * yaw - 0.052 * roll) * (1. - 0.72 * drive) + support * 0.04,
			-0.064 - 0.024 * lean - yaw.abs() * 0.017 + 0.014 * support.abs(),
			0.08 * lean + 0.009 * velocity.z,
		);
		self.load = self.load.lerp(shift, 1. - (-24. * dt).exp());
		let at = p[0];
		let turn = Quat::from_rotation_y(0.37 * yaw + 0.09 * support);
		let rotation = m[0].to_scale_rotation_translation().1.slerp(turn, w);
		let center = m[0].transform_point3(at).lerp(at + self.load, w);
		let hips = Mat4::from_rotation_translation(rotation, center - rotation * at);
		// Blend out the base gait's bob as the stance takes over. The
		// upper body keeps its own rotation, and the grip pass runs last.
		let delta = p[1] + self.load - m[1].transform_point3(p[1]);
		let offset = Mat4::from_translation(delta * w);
		for i in [1, 2, 9, 10, 11, 12, 13, 14, 15, 17, 18] {
			m[i] = offset * m[i];
		}
		m[0] = hips;
		m[16] = hips * m[16];
		for (i, foot) in [3, 6].into_iter().zip(self.feet) {
			let base = m[i + 2].transform_point3(p[i + 2]);
			let ankle = base.lerp(foot + Vec3::Y * p[i + 2].y, w);
			leg(m, p, i, ankle, w);
		}
		true
	}
}

fn leg(m: &mut [Mat4; JOINTS], p: &[Vec3; JOINTS], i: usize, ankle: Vec3, w: f32) {
	let hip = m[0].transform_point3(p[i]);
	let thigh = p[i + 1] - p[i];
	let shin = p[i + 2] - p[i + 1];
	let (a, b) = (thigh.length(), shin.length());
	// Keep the support sole on the floor at full stride. Limit the
	// horizontal span before solving, leaving a little bend in the knee.
	let reach = (a + b) * (1. - 0.028 * w);
	let height = (ankle.y - hip.y).clamp(-reach, reach);
	let span = (reach * reach - height * height).max(0.).sqrt();
	let axis = (ankle - hip).with_y(0.).clamp_length_max(span).with_y(height);
	let dir = axis.normalize_or(Vec3::NEG_Y);
	let distance = axis.length().clamp((a - b).abs() + 1e-5, a + b - 1e-5);
	let along = (a * a - b * b + distance * distance) / (2. * distance);
	let side = p[i].x.signum();
	let pole = Vec3::new(side * 0.46, 0., 1.);
	let bend = (pole - dir * dir.dot(pole)).normalize_or(Vec3::Z);
	let knee = hip + dir * along + bend * (a * a - along * along).max(0.).sqrt();
	let end = hip + dir * distance;
	for (j, from, to, rest) in [(i, hip, knee, thigh), (i + 1, knee, end, shin)] {
		let q = Quat::from_rotation_arc(rest.normalize(), (to - from).normalize_or(dir));
		m[j] = Mat4::from_rotation_translation(q, from - q * p[j]);
	}
	let toe = Quat::from_rotation_y(side * 0.27);
	let rotation = m[i + 2].to_scale_rotation_translation().1.slerp(toe, w);
	m[i + 2] = Mat4::from_rotation_translation(rotation, end - rotation * p[i + 2]);
}

#[cfg(test)]
mod tests {
	use super::*;

	const DT: f32 = 1. / 60.;

	fn pivots() -> [Vec3; JOINTS] {
		let mut p = [Vec3::ZERO; JOINTS];
		p[0].y = 0.43;
		p[1].y = 0.49;
		for (i, side) in [(3, -1.), (6, 1.)] {
			p[i] = Vec3::new(side * 0.06, 0.42, 0.);
			p[i + 1] = Vec3::new(side * 0.073, 0.221, 0.);
			p[i + 2] = Vec3::new(side * 0.073, 0.045, 0.);
		}
		p
	}

	#[test]
	fn planted_cuts_shift_the_hips_without_moving_the_soles() {
		let p = pivots();
		let mut gait = Footwork::default();
		for side in [-1., 1.] {
			let mut m = [Mat4::IDENTITY; JOINTS];
			for _ in 0..24 {
				m = [Mat4::IDENTITY; JOINTS];
				assert!(gait.apply(
					&mut m,
					&p,
					GlobalTransform::IDENTITY,
					DT,
					Some(Quat::from_rotation_y(side * 0.56))
				));
			}
			let hips = m[0].transform_point3(p[0]);
			assert!(hips.x * side > 0.03 && hips.y < 0.38);
			for (j, foot) in [3, 6].into_iter().zip(HOME) {
				let ankle = m[j + 2].transform_point3(p[j + 2]);
				assert!(ankle.abs_diff_eq(foot + Vec3::Y * p[j + 2].y, 1e-5));
				let knee = m[j].transform_point3(p[j + 1]);
				let hip = m[0].transform_point3(p[j]);
				let bend = (knee - hip).angle_between(ankle - knee).to_degrees();
				assert!((45.0..80.0).contains(&bend), "knee flexion {bend}");
				assert!(knee.z > hip.z.max(ankle.z));
				assert!(ankle.abs_diff_eq(m[j + 1].transform_point3(p[j + 2]), 1e-5));
				assert!(knee.abs_diff_eq(m[j + 1].transform_point3(p[j + 1]), 1e-5));
			}
		}
		// Release retires the overlay and hands back the untouched mailbox.
		let base = [Mat4::from_translation(Vec3::Y * 0.01); JOINTS];
		let mut m = base;
		for _ in 0..12 {
			m = base;
			gait.apply(&mut m, &p, GlobalTransform::IDENTITY, DT, None);
		}
		assert_eq!(m, base);
	}

	#[test]
	fn ground_contact_survives_full_speed_steps_at_different_frame_rates() {
		let p = pivots();
		for fps in [24, 60, 120] {
			let dt = 1. / fps as f32;
			for direction in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
				let mut gait = Footwork::default();
				for frame in 0..fps * 2 {
					let mut m = [Mat4::IDENTITY; JOINTS];
					let distance = ((frame as f32 * dt - 0.4) * 3.3).max(0.);
					let root = Transform::from_translation(direction * distance)
						.with_scale(Vec3::splat(1.9));
					gait.apply(&mut m, &p, root.into(), dt, Some(Quat::from_rotation_y(0.56)));
					let heights = [5, 8].map(|i| m[i].transform_point3(p[i]).y - p[i].y);
					assert!(
						heights[0].min(heights[1]).abs() < 1e-5,
						"height {heights:?}, frame {frame} at {fps} Hz"
					);
				}
			}
		}
	}

	#[test]
	fn sidestep_plants_one_foot_and_settles_after_reversing() {
		let mut gait = Footwork::default();
		let mut root = GlobalTransform::IDENTITY;
		gait.advance(root, DT);
		for i in 1..=8 {
			root = GlobalTransform::from_translation(Vec3::X * (DT * i as f32 * 0.5));
			gait.advance(root, DT);
			assert!(root.transform_point(gait.feet[0]).abs_diff_eq(HOME[0], 1e-5));
			assert!(gait.feet[1].y > 0.);
		}
		let mut lifted = [false; 2];
		for i in 0..60 {
			root = GlobalTransform::from_translation(Vec3::NEG_X * (DT * i as f32 * 1.65));
			gait.advance(root, DT);
			assert!(gait.feet[0].x < gait.feet[1].x);
			assert_eq!(gait.feet[0].y.min(gait.feet[1].y), 0.);
			for (flag, foot) in lifted.iter_mut().zip(gait.feet) {
				*flag |= foot.y > 0.03;
			}
		}
		assert_eq!(lifted, [true, true]);
		for _ in 0..36 {
			gait.advance(root, DT);
		}
		for (foot, home) in gait.feet.into_iter().zip(HOME) {
			assert!(foot.distance(home) < 0.018 && foot.y == 0.);
		}
		gait.advance(GlobalTransform::IDENTITY, DT);
		assert_eq!(gait.feet, HOME);
	}
}
