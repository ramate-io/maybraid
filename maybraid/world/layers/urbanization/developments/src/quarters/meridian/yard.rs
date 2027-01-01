//! The cross streets set the limits of travel for each gantry.
use super::*;

const ENAMEL: u32 = alloy(0x327075);
const SAFETY: u32 = alloy(0xe48332);

pub(super) fn build(q: &mut Quarter, plan: MeridianPlan) {
	let [a, b, c] = plan.crossings();
	let x = if plan.is_long() { 23. } else { 10.8 };
	let front = (a + b) * 0.5;
	let back = (b + c) * 0.5;
	q.section(v(x, 0., front), 0., |q| {
		gantry(q, a - b - 5.);
		engine(q);
		q.view("meridian-crane", v(-7.4, 1.66, 9.6), v(0., 4.2, 0.), 1.17);
		q.view("meridian-engine", v(2.7, 1.63, 4.8), v(0., 2.35, 0.), 1.26);
	});
	q.section(v(-x, 0., back), 0., |q| {
		cargo(q, b - c - 5.);
		q.view("meridian-cargo", v(8.4, 2.15, 10.6), v(0., 1.61, 1.), 1.13);
	});
	if plan.is_long() {
		q.section(v(-x, 0., front), PI, |q| cargo(q, a - b - 5.));
		q.section(v(x, 0., back), 0., |q| {
			gantry(q, b - c - 5.);
			q.section(v(0., 0., -6.), 0., engine);
			q.section(v(0., 0., 5.), 0., engine);
		});
	}
	q.view("meridian-yard", v(-x * 0.7, 7.6, 6.), v(x * 0.4, 1., b), 1.2);
}

fn gantry(q: &mut Quarter, track: f32) {
	for s in [-1., 1.] {
		let foot = v(s * 3.87, 0., 0.);
		q.block(foot + Vec3::Y * 0.042, v(0.55, 0.084, track), INK);
		q.block(foot + Vec3::Y * 0.091, v(0.17, 0.052, track), COPPER);
		q.block(foot + Vec3::Y * 0.47, v(1., 0.74, 4.2), TEAL);
		for end in [-1., 1.] {
			let heel = foot + v(0., 0.79, 1.64 * end);
			q.instance(
				Form::Frustum(1000),
				heel + v(0.46 * s, -0.36, 0.),
				v(0.36, 0.18, 0.36),
				Quat::from_rotation_z(FRAC_PI_2),
				INK,
			);
			q.instance(
				Form::Frustum(1000),
				heel + v(0.57 * s, -0.36, 0.),
				v(0.23, 0.07, 0.23),
				Quat::from_rotation_z(FRAC_PI_2),
				COPPER,
			);
			q.beam(heel, v(s * 3.34, 8.17, 0.), 0.52, ENAMEL);
			q.block(heel + v(0., -0.23, end * 0.47), v(0.74, 0.23, 0.06), LAMP);
			q.beam(v(3.58 * s, 5.4, 0.61 * end), v(1.87 * s, 8., 0.61 * end), 0.24, COPPER);
		}
		for i in -2..=2 {
			let x = i as f32 * 1.36;
			q.beam(v(x - 0.58, 8.41, s * 0.854), v(x + 0.58, 7.89, s * 0.854), 0.11, COPPER);
		}
		q.block(v(0., 8.22, s * 0.59), v(9.26, 0.88, 0.49), ENAMEL);
		q.block(v(0., 8.54, s * 0.86), v(9.33, 0.12, 0.13), SAFETY);
		q.block(v(0., 7.73, s * 0.59), v(6.27, 0.11, 0.2), INK);
		q.beam(v(s * 0.66, 7.59, 0.), v(s * 0.66, 4.63, 0.), 0.061, INK);
		q.beam(v(s * 0.93, 4.57, 0.), v(s * 1.46, 3.28, 0.), 0.16, SAFETY);
		q.beam(v(s * 1.46, 3.28, 0.), v(s * 1.15, 2.94, 0.), 0.17, INK);
	}
	q.block(v(0., 8.56, 0.), v(2.1, 1.23, 1.94), SAFETY);
	q.block(v(0., 7.56, 0.), v(1.87, 0.74, 1.42), INK);
	q.block(v(0., 7.16, 0.), v(1.15, 0.08, 0.89), OPAL);
	q.block(v(0., 4.59, 0.), v(2.22, 0.39, 0.53), TEAL);
	q.block(v(0., 4.54, 0.28), v(1.6, 0.11, 0.06), LAMP);
	// Operator's lectern at the near end of the bogie.
	q.batter(v(-3.91, 1.12, 1.31), v(0.51, 1.1, 0.46), 0.76, INK);
	let tilt = Quat::from_rotation_x(-0.49);
	q.rot(v(-3.91, 1.61, 1.36), v(1.06, 0.21, 0.61), tilt, COPPER);
	q.rot(v(-3.91, 1.61, 1.36) + tilt * Vec3::Y * 0.11, v(0.88, 0.05, 0.39), tilt, OPAL);
}

fn engine(q: &mut Quarter) {
	let hub = v(0., 1.96, 0.);
	for side in [-1., 1.] {
		q.batter(v(0., 0.41, side * 1.09), v(3.58, 0.82, 0.74), 0.69, TEAL);
		q.torus(
			hub + Vec3::Z * (side * 1.09),
			1.32,
			0.13,
			Quat::from_rotation_x(FRAC_PI_2),
			COPPER,
		);
	}
	let axis = Quat::from_rotation_x(FRAC_PI_2);
	for (z, r, d, mat) in [
		(0., 1.27, 2.95, INK),
		(-1.68, 1.04, 0.55, BRONZE),
		(0., 1.32, 1.4, ENAMEL),
		(1.5, 1.38, 0.34, COPPER),
		(1.71, 1.23, 0.14, TEAL),
		(1.8, 1.03, 0.08, INK),
	] {
		q.instance(Form::Frustum(1000), hub + Vec3::Z * z, v(r, d, r), axis, mat);
	}
	q.group(Detail::Facade, |q| {
		for k in 0..12 {
			let turn = Quat::from_rotation_z(k as f32 * TAU / 12.);
			q.rot(
				hub + turn * v(0., 0.66, 1.87),
				v(0.18, 0.75, 0.12),
				turn * Quat::from_rotation_z(0.32),
				COPPER,
			);
		}
		q.ball(hub + Vec3::Z * 1.91, v(0.45, 0.45, 0.27), ENAMEL);
		q.torus(hub + Vec3::Z * 2.04, 0.43, 0.052, axis, OPAL);
	});
}

fn cargo(q: &mut Quarter, length: f32) {
	q.block(v(0., 0.069, 0.), v(7.4, 0.14, length), DARK);
	for s in [-1., 1.] {
		q.block(v(3.51 * s, 0.15, 0.), v(0.15, 0.04, length), SAFETY);
	}
	for (i, z) in [0., -5., 5.].into_iter().enumerate() {
		if z != 0. && length < 15. {
			continue;
		}
		for (j, x) in [-1.67, 1.67].into_iter().enumerate() {
			for k in 0..=usize::from(i % 2 == j) {
				let p = v(x, 0.94 + k as f32 * 1.6, z);
				q.batter(p, v(2.81, 1.54, 3.68), 0.94, [ENAMEL, BONE, BRONZE][(i + j + k) % 3]);
				for edge in [-1., 1.] {
					let face = p + v(edge * 1.38, 0., 0.);
					q.beam(face + v(0., -0.6, -1.69), face + v(0., 0.6, 1.69), 0.127, COPPER);
					q.block(face + v(0., 0.55, 0.), v(0.16, 0.14, 3.67), TEAL);
					q.block(p + Vec3::X * (edge * 1.08), v(0.17, 1.6, 3.76), INK);
				}
				q.block(
					p + v(0., 0.21, 1.84),
					v(0.91, 0.23, 0.07),
					if k == 0 { COPPER } else { OPAL },
				);
			}
		}
	}
}
