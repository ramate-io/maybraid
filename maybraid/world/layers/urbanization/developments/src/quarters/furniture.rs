//! Shared table settings in local room coordinates.
use super::*;
const INK: u32 = 0x262438;

pub(super) fn scrolls(q: &mut Quarter) {
	q.block(vec3(0.35, 0.954, 0.), vec3(1.72, 0.021, 1.15), matte(0xf2d8a4));
	for x in [-0.54, 1.24] {
		q.rot(
			vec3(x, 1.035, 0.),
			vec3(0.085, 1.22, 0.085),
			Quat::from_rotation_x(FRAC_PI_2),
			matte(0xe9c887),
		);
	}
	for i in 0..6 {
		q.block(
			vec3(0.32, 0.969, -0.4 + i as f32 * 0.14),
			vec3(if i % 3 == 0 { 0.69 } else { 1.12 }, 0.007, 0.025),
			matte(INK),
		);
	}
	q.cone(vec3(-1.12, 1.06, 0.), 0.19, 0.115, 0.29, glaze(0x27423b));
}

pub(super) fn table(q: &mut Quarter) {
	for x in [-1.15, 1.15] {
		q.block(vec3(x, 0.41, 0.), vec3(0.28, 0.82, 1.18), alloy(0x39414b));
	}
	q.block(vec3(0., 0.83, 0.), vec3(3.53, 0.16, 1.52), wood(0xa55d35));
	q.block(vec3(0., 0.92, 0.), vec3(0.97, 0.026, 1.54), cloth(0x17606a));
}

pub(super) fn benches(q: &mut Quarter) {
	for z in [-1.39, 1.39] {
		q.block(vec3(0., 0.21, z), vec3(3.25, 0.42, 0.43), wood(0x66362a));
		q.block(vec3(0., 0.46, z), vec3(3.36, 0.09, 0.52), cloth(0xb36436));
	}
}

pub(super) fn meal(q: &mut Quarter) {
	for x in [-1.21, 0., 1.21] {
		q.cone(vec3(x, 1.03, 0.), 0.17, 0.31, 0.21, glaze(0x2c6972));
		for i in 0..3 {
			let a = i as f32 * TAU / 3.;
			q.ball(
				vec3(x + 0.14 * a.cos(), 1.17, 0.14 * a.sin()),
				Vec3::splat(0.119),
				matte(if i == 1 { 0xbe4034 } else { 0xe9912e }),
			);
		}
	}
}
