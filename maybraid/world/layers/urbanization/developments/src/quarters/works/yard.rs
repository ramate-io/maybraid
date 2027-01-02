//! Open freight yards and the quench house fed by the supply arcade.
use super::*;

/// A portal gantry straddling local X, travelling along Z.
pub(super) fn gantry(k: &mut Kit, at: Vec3, span: f32, height: f32, track: f32) {
	k.at(at, 0., |k| {
		for s in [-1., 1.] {
			let x = s * span;
			k.paint(x - 0.2, x + 0.2, -track, track, 0., IRON);
			k.b(v(x, 0.6, 0.), v(1.2, 1.2, 7.), TEAL);
			for e in [-1., 1.] {
				k.q.beam(v(x, 1., e * 3.), v(x, height, e * 0.8), 0.7, TEAL);
			}
			k.b(v(0., height + 0.6, s * 1.), v(span * 2. + 3., 1.3, 0.7), SAFETY);
		}
		k.b(v(span * 0.3, height + 1.8, 0.), v(3., 1.6, 3.4), TEAL);
		k.b(v(span * 0.3, height - 1.6, 1.8), v(2., 2.2, 2.), BONE);
		k.near(|q| {
			for s in [-0.8, 0.8] {
				q.block(v(span * 0.3 + s, height * 0.75, 0.), v(0.1, height * 0.5, 0.1), IRON);
			}
			q.block(v(span * 0.3, height * 0.5, 0.), v(2.6, 0.4, 5.8), IRON);
			q.block(v(span * 0.3, height * 0.5 - 1.5, 0.), v(2.5, 2.5, 5.8), RUST);
		});
	});
}

/// A stationary freight wagon on its bogies, long axis along Z.
pub(super) fn wagon(k: &mut Kit, at: Vec3, key: u32) {
	k.b(at + Vec3::Y * 1.1, v(3., 0.5, 11.), IRON);
	for e in [-3.6, 3.6] {
		k.d(at + v(0., 0.45, e), v(2.4, 0.9, 2.6), PLINTH);
	}
	let c = k.pick(key, &[TEAL, RUST, BONE, SLATE, SAFETY]);
	if k.u(key + 1) < 0.4 {
		k.q.instance(
			Form::Frustum(1000),
			at + Vec3::Y * 2.8,
			v(1.45, 10., 1.45),
			Quat::from_rotation_x(FRAC_PI_2),
			c,
		);
		k.d(at + Vec3::Y * 2.8, v(2., 2., 9.), c);
	} else {
		k.b(at + Vec3::Y * 2.7, v(2.8, 2.7, 10.), c);
		k.d(at + Vec3::Y * 4.1, v(2.9, 0.15, 10.1), IRON);
	}
}

pub(super) fn build(k: &mut Kit) {
	// Central through track with sidings on both flanks.
	for x in [-14., 0., 14.] {
		for s in [-0.9, 0.9] {
			k.paint(x + s - 0.1, x + s + 0.1, -30., 30., 0., IRON);
		}
	}
	for s in [-1., 1.] {
		let key = if s < 0. { 100 } else { 200 };
		for i in 0..3 {
			let z = -16. + i as f32 * 13.;
			if k.u(key + i) < 0.8 {
				wagon(k, v(s * 14., 0., z), key + 10 + i * 5);
			}
		}
		for i in 0..6 {
			let z = -22. + i as f32 * 8.;
			let n = 1 + (k.u(key + 40 + i) * 2.9) as usize;
			k.crate_stack(v(s * 20.5, 0., z), key + 50 + i * 11, n);
		}
		for i in 0..3 {
			let z = -14. + i as f32 * 12.;
			if (i == 1) == (s < 0.) {
				continue;
			}
			k.crate_stack(
				v(s * 7.5, 0., z),
				key + 130 + i * 11,
				1 + (k.u(key + 90 + i) * 1.9) as usize,
			);
		}
		k.span(v(s * 23.6, 0., -30.), v(s * 24., 2.4, 30.), PLINTH);
		k.post_lamp(v(s * 4., 0., -27.));
		k.post_lamp(v(s * 4., 0., 27.));
	}
	let z = (k.u(3) - 0.5) * 20.;
	gantry(k, v(0., 0., z), 17.5, 14., 28.);
	// Yard office.
	let o = v(-8., 0., 24.);
	k.wall_x(o.x - 3., o.x + 3., o.z - 2.5, 0.3, 0., 3.4, &[(o.x, 1., 2.5)], BONE);
	k.wall_x(o.x - 3., o.x + 3., o.z + 2.5, 0.3, 0., 3.4, &[], BONE);
	for s in [-1., 1.] {
		k.wall_z(o.z - 2.5, o.z + 2.5, o.x + s * 3., 0.3, 0., 3.4, &[], BONE);
	}
	k.b(o + Vec3::Y * 3.6, v(7., 0.4, 6.), TEAL);
	k.near(|q| {
		q.section(o + v(0., 0., 1.2), 0., |q| {
			furniture::table(q);
			furniture::scrolls(q);
		})
	});
	// Signal mast.
	k.b(v(10., 12., 26.), v(0.8, 24., 0.8), IRON);
	k.b(v(10., 23., 26.), v(5., 0.5, 0.5), IRON);
	k.d(v(8., 22., 26.), v(0.6, 1.2, 0.6), OPAL);
	k.stroll(v(-2.6, 0., -20.), v(-2.6, 0., 16.), 0.6);
	k.q.view("works-yard", v(2., 1.7, -28.), v(0., 6., 0.), 1.2);
}

/// Header tank and quench basins. The supply arcade lands on the tank
/// at local (0, WorksLink::INTAKE, 4).
pub(super) fn cistern(k: &mut Kit) {
	let c = v(0., 0., 6.);
	let top = WorksLink::INTAKE;
	// Drum on a battered plinth.
	k.q.cylinder(c + Vec3::Y * (top * 0.5), 7., top, BRICK);
	k.q.cylinder(c + Vec3::Y * (top + 3.), 9., 6., TEAL);
	k.q.cylinder(c + Vec3::Y * (top + 0.2), 9.4, 0.6, IRON);
	k.q.cylinder(c + Vec3::Y * (top + 6.), 9.4, 0.6, COPPER);
	k.q.cone(c + Vec3::Y * (top + 8.3), 9.2, 1.5, 4., ROOF);
	k.q.cylinder(c + Vec3::Y * (top + 11.5), 1., 3., IRON);
	for i in 0..8 {
		let a = i as f32 * TAU / 8. + 0.39;
		let p = c + v(a.sin() * 7.2, 0., a.cos() * 7.2);
		k.q.rot(p + Vec3::Y * top * 0.5, v(1.2, top, 1.2), Quat::from_rotation_y(a), PLINTH);
	}
	// Quench basins either side of the approach.
	for s in [-1., 1.] {
		let x = s * 11.;
		k.b(v(x, 0.45, -9.), v(10., 0.9, 12.), PLINTH);
		k.b(v(x, 0.92, -9.), v(8.8, 0.06, 10.8), WATER);
		k.q.beam(c + v(s * 6., 8., -3.), v(x, 8., -6.), 1., COPPER);
		k.b(v(x, 4.5, -6.), v(1., 7., 1.), COPPER);
		k.d(v(x, 1.2, -6.), v(1.6, 0.6, 1.6), IRON);
		// Pump house.
		let p = v(s * 13., 0., 10.);
		k.b(p + Vec3::Y * 3., v(7., 6., 10.), BONE);
		k.q.vault(p + Vec3::Y * 6., v(7.6, 2.5, 10.6), ROOF);
		k.d(p + v(0., 1.6, -5.05), v(3., 3.2, 0.1), IRON);
		k.d(p + v(s * 3.55, 3.5, 0.), v(0.1, 2., 7.), GLASS);
	}
	k.stroll(v(-3.5, 0., -16.), v(-3.5, 0., -4.), 0.6);
	k.q.view("works-cistern", v(0., 1.7, -17.), v(0., 12., 6.), 1.2);
}
