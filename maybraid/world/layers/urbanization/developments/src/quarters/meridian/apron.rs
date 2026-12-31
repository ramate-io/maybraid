//! The pit is a void between five slabs. The rails span it, leaving
//! a standing-height service aisle below the keel even on a busy quay.
use super::*;
const DEPTH: f32 = 3.24;

pub(super) fn rail(q: &mut Quarter, a: Vec3, b: Vec3) {
	let length = a.distance(b);
	if length < 0.13 {
		return;
	}
	let n = (length / 2.3).ceil() as usize;
	q.beam(a + Vec3::Y * 0.19, b + Vec3::Y * 0.19, 0.31, TEAL);
	q.group(Detail::Facade, |q| {
		for (y, w, mat) in [(1.04, 0.123, COPPER), (0.55, 0.055, INK)] {
			q.beam(a + Vec3::Y * y, b + Vec3::Y * y, w, mat);
		}
		for i in 0..=n {
			let p = a.lerp(b, i as f32 / n as f32);
			q.beam(p, p + Vec3::Y * 1.05, 0.121, INK);
			q.block(p + Vec3::Y * 0.31, Vec3::splat(0.205), BRONZE);
		}
	});
}
pub(super) fn approach(q: &mut Quarter) {
	q.block(v(0., -0.61, 42.), v(14., 1.22, 20.), ashlar(0xb98a67));
	q.batter(v(0., -6.3, 57.), v(18., 12., 12.), 0.95, basalt(0x845c49));
	q.block(v(0., -0.15, 57.), v(17.3, 0.3, 12.), flagstone(0xac825d));
	for i in 0..30 {
		q.block(
			v(0., -0.18 * i as f32 - 0.17, 63.175 + i as f32 * 0.35),
			v(10., 0.34, 0.351),
			flagstone(0xc89f72),
		);
	}
	for s in [-1., 1.] {
		// Plant the outer corners without narrowing the customs threshold.
		for (x, z) in [(13.1, 22.), (34., 30.), (41.3, 30.)] {
			let p = v(s * x, 0., z);
			q.cone(p + Vec3::Y * 0.55, 1.14, 1.52, 1.1, TEAL);
			q.cylinder(p + Vec3::Y * 1.07, 1.57, 0.14, COPPER);
			q.cylinder(p + Vec3::Y * 1.16, 1.36, 0.059, DARK);
			q.trees.push(q.point(p + Vec3::Y * 1.17));
		}
		let x = 6.73 * s;
		if s > 0. {
			rail(q, v(x, 0., 32.), v(x, 0., park::Z - 3.));
			rail(q, v(x, 0., park::Z + 3.), v(x, 0., 62.8));
		} else {
			rail(q, v(x, 0., 32.), v(x, 0., 62.8));
		}
		for z in [33., 41., if s > 0. { 53.6 } else { 51. }, 61.] {
			let p = v(x, 0., z);
			q.batter(p - Vec3::Y * 5., v(2.6, 12.8, 2.56), 0.52, DARK);
			q.cone(p + Vec3::Y * 1.57, 0.58, 0.32, 0.35, BRONZE);
			q.ball(p + Vec3::Y * 2.04, v(0.22, 0.59, 0.22), LAMP);
			q.arc(
				p + Vec3::Y * 2.15,
				v(0.56, 0.91, 0.14),
				Quat::from_rotation_y(0.6 * s),
				234,
				88,
				COPPER,
			);
		}
		q.beam(v(s * 4.85, 1., 63.), v(s * 4.85, -4.4, 73.5), 0.14, COPPER);
		for i in 0..6 {
			q.block(
				v(s * 4.85, 0.32 - i as f32 * 0.9, 63.35 + 1.75 * i as f32),
				v(0.25, 1.36, 0.25),
				INK,
			);
		}
		q.block(v(2.93 * s, 0.017, 34.), v(0.32, 0.035, 57.), tessera(0x207779));
		q.block(v(3.18 * s, 0.019, 34.), v(0.08, 0.041, 57.), COPPER);
	}
	for j in 0..12 {
		for s in [-1., 1.] {
			q.rot(
				v(1.27 * s, 0.013, 60. - 4.6 * j as f32),
				v(2.58, 0.032, 0.19),
				Quat::from_rotation_y(-s * 0.29),
				BRONZE,
			);
		}
	}
}

pub(super) fn build(q: &mut Quarter, b: Bay) {
	let end = b.half;
	let shift = b.shift;
	// The foundation reaches x=7 in this local frame.
	let pier = |q: &mut Quarter, x: f32, xx: f32, z: f32, zz: f32, top: f32| {
		q.block(
			v((x + xx) * 0.5, (top - 13.) * 0.5, (z + zz) * 0.5),
			v(xx - x, 13. + top, zz - z),
			basalt(0x68565a),
		);
	};
	pier(q, 7., 8., -end, end, 0.);
	pier(q, 17., 22., -end, end, 0.);
	pier(q, 8., 17., -end, shift - 9., 0.);
	pier(q, 8., 17., shift + 9., end, 0.);
	pier(q, 8., 17., shift - 9., shift + 9., -DEPTH);
	rail(q, v(21.73, 0., -end), v(21.73, 0., end));
	q.section(Vec3::Z * shift, 0., |q| {
		for j in 1..=18 {
			q.block(
				v(15.9, -0.18 * j as f32 - 0.11, -9. + (j as f32 - 0.5) * 0.34),
				v(2., 0.22, 0.341),
				flagstone(0x95755a),
			);
		}
		q.beam(v(16.82, 0.96, -9.), v(16.82, 0.96 - DEPTH, -2.88), 0.095, COPPER);
		for z in [-9.16, 9.16] {
			rail(q, v(7.93, 0., z), v(if z < 0. { 14.66 } else { 17.1 }, 0., z));
		}
		rail(q, v(17.16, 0., -9.), v(17.16, 0., 9.));
		for x in [8.04, 16.96] {
			for y in [-0.36, -2.76] {
				q.block(v(x, y, 0.), v(0.15, 0.19, 17.98), INK);
				q.block(v(x + (12.5 - x) * 0.019, y, 0.), v(0.035, 0.06, 17.96), OPAL);
			}
		}
		for x in [10.8, 14.2] {
			q.block(v(x, 0.22, 0.), v(0.44, 0.54, 19.6), INK);
			q.block(v(x, 0.5, 0.), v(0.32, 0.073, 19.51), COPPER);
			for z in [-6.54, 0., 6.54] {
				let p = v(x, 0., z);
				q.batter(p - Vec3::Y * 1.65, v(0.76, 3.31, 1.25), 0.6, DARK);
				q.block(p + Vec3::Y * 0.58, v(0.73, 0.17, 1.59), BRONZE);
				q.beam(p + Vec3::Y * 0.65, v(x + (12.5 - x) * 0.53, 1.09, z), 0.25, INK);
			}
		}
		for z in [-5.9, 5.9] {
			for (x, s) in [(7.3, 1.), (18.1, -1.)] {
				let p = v(x, 0., z);
				q.batter(p + Vec3::Y * 0.53, v(1.31, 1.06, 1.69), 0.84, TEAL);
				let lift = if b.ship.is_some() { 1.7 } else { 3.38 };
				let end = p + v(s * 1.77, lift, 0.);
				for dz in [-0.39, 0.39] {
					q.beam(p + v(0., 0.93, dz), end + Vec3::Z * dz, 0.25, COPPER);
					q.beam(p + v(-s * 0.47, 0.38, dz), end + v(-s * 0.58, -0.16, dz), 0.18, INK);
				}
				q.instance(
					Form::Frustum(1000),
					end,
					v(0.35, 1.31, 0.35),
					Quat::from_rotation_x(FRAC_PI_2),
					INK,
				);
				q.block(end + v(s * 0.31, 0.29, 0.), v(0.25, 0.34, 1.04), BRASS);
			}
		}
		if let Some(class) = b.ship {
			// Short stair and a docking tongue meet the port side hatch.
			for j in 1..=8 {
				q.block(
					v(5.72 + (j as f32 - 0.5) * 0.34, j as f32 * 0.18 - 0.103, -2.),
					v(0.342, 0.206, 2.28),
					TEAL,
				);
			}
			q.block(v(9.69, 1.33, -2.), v(2.51, 0.22, 2.28), wood(0x955730));
			for z in [-3.14, -0.86] {
				q.beam(v(5.72, 1., z), v(8.44, 2.44, z), 0.11, COPPER);
				q.beam(v(8.44, 2.44, z), v(10.42, 2.44, z), 0.105, COPPER);
				for x in [5.72, 8.44, 10.42] {
					let h = if x < 6. { 0. } else { 1.44 };
					q.block(v(x, 0.47 + h, z), v(0.13, 1.05, 0.13), INK);
				}
			}
			rail(q, v(7.86, 0., -9.), v(7.86, 0., -3.25));
			rail(q, v(7.86, 0., -0.74), v(7.86, 0., 9.));
			q.section(v(12.5, 2.12, 0.), 0., |q| vessel::build(q, class, b.dye));
		} else {
			rail(q, v(7.86, 0., -9.), v(7.86, 0., 9.));
		}
		for z in [-6., 0., 6.] {
			q.block(v(19.6, 0.018, z), v(0.53, 0.036, 5.98), tessera(0x277677));
			for j in -2..=2 {
				q.rot(
					v(19.57, 0.046, z + j as f32 * 1.09),
					v(0.58, 0.036, 0.133),
					Quat::from_rotation_y(0.47),
					BRASS,
				);
			}
		}
	});
}
