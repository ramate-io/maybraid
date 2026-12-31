//! Side stairs run from the pool through open roof slots to the aqueduct.
use super::*;

pub(super) fn build(q: &mut Quarter) {
	for s in [-1., 1.] {
		// Continue the gate's inset tile along the inner wall. The three
		// deep sills rise with the steps, clear of the handrail.
		for j in 0..3 {
			let z = 29. - 5.27 + (1.5 + j as f32) * 2.56;
			let sill = v(s * 19.04, COURT + (z - 24.8) * (WALK - COURT) / 15.6, z);
			q.block(sill, v(0.54, 0.2, 1.12), marble(0xe0c5a5));
			q.block(sill + Vec3::Y * 1.61, v(0.28, 3.06, 0.96), tessera(0x205668));
			q.block(sill + v(-s * 0.16, 1.61, 0.), v(0.05, 3.06, 0.08), GOLD);
			q.ball(sill + v(-s * 0.16, 2.66, 0.), v(0.14, 0.34, 0.14), glow(0xffbd68));
		}
		q.block(v(s * 14.46, 2.37, 29.22), v(10.1, 0.04, 14.11), flagstone(0xc58156));
		q.block(v(s * 14.45, 2.37, 36.63), v(3., 0.04, 0.87), flagstone(0xc58156));
		let stair = v(s * 15.25, COURT, 24.8);
		for j in 0..60 {
			let height = (WALK - COURT) * (j + 1) as f32 / 60.;
			q.block(
				stair + v(0., height * 0.5, (j as f32 + 0.5) * 0.26),
				v(2.61, height, 0.26),
				flagstone(0xd6a577),
			);
		}
		for side in [-1., 1.] {
			let foot = stair + v(1.2 * side, 1., 0.);
			q.beam(foot, foot + v(0., WALK - COURT, 15.6), 0.15, GOLD);
			for j in 0..=6 {
				q.block(
					foot + v(0., (WALK - COURT) * j as f32 / 6. - 0.5, 2.6 * j as f32),
					v(0.13, 1., 0.13),
					INK,
				);
			}
		}
		q.block(v(s * 15.25, WALK - 0.21, 40.9), v(2.66, 0.42, 1.), JADE);
		for j in 0..5 {
			let x = s * (4.5 + 9. * j as f32);
			let at = v(x, 0., 43.);
			q.batter(at + v(s * 4.5, 6.2, 0.), v(2.55, 12.4, 3.7), 0.7, CLAY);
			q.arc(
				at + Vec3::Y * 8.,
				v(4.62, 4.49, 2.76),
				Quat::IDENTITY,
				180,
				78,
				ashlar(0xcd9865),
			);
			for side in [-1., 1.] {
				q.arc(
					at + v(0., 8., 1.42 * side),
					v(4.61, 4.52, 0.16),
					Quat::IDENTITY,
					180,
					94,
					JADE,
				);
			}
		}
	}
	q.batter(v(0., 6.2, 43.), v(2.55, 12.4, 3.7), 0.7, CLAY);
	q.block(v(0., WALK - 0.69, 43.), v(90., 1.38, 3.2), CLAY);
	q.block(v(0., WALK + 0.06, 44.12), v(90., 0.12, 0.83), WATER);
	for (x, l) in [(-30.8, 28.4), (0., 27.8), (30.8, 28.4)] {
		q.block(v(x, WALK + 0.47, 41.48), v(l, 0.94, 0.16), JADE);
		q.block(v(x, WALK + 0.98, 41.48), v(l, 0.09, 0.18), GOLD);
	}
	q.block(v(0., WALK + 0.47, 44.56), v(90., 0.94, 0.15), JADE);
	for s in [-1., 1.] {
		q.block(v(s * 44.94, WALK + 0.46, 43.), v(0.14, 0.93, 3.2), INK);
	}
	q.view("orra-sills", v(15.24, 6.57, 28.11), v(19., 7.86, 30.02), 1.38);
	q.view("orra-climb", v(15.25, 8.77, 31.39), v(15.25, 13.74, 39.89), 1.25);
	// Cast spillways interrupt the parapet at the support piers.
	for j in -4..=4 {
		let p = v(9. * j as f32, WALK, 44.33);
		q.batter(p + Vec3::Y * 0.97, v(0.86, 1.94, 0.73), 0.49, INK);
		q.torus(p + Vec3::Y * 2.09, 0.53, 0.073, Quat::from_rotation_z(FRAC_PI_2), GOLD);
		q.block(p + v(0., 0.99, -0.44), v(0.26, 1.74, 0.09), JADE);
	}
	for x in [-36., -9., 9., 36.] {
		for z in [41.56, 44.34] {
			q.batter(v(x, WALK + 1.74, z), v(0.47, 3.48, 0.38), 0.63, INK);
		}
		q.section(v(x, WALK + 3.33, 43.), FRAC_PI_2, |q| {
			q.arc(Vec3::ZERO, v(1.61, 1.91, 0.47), Quat::IDENTITY, 180, 82, JADE);
			q.arc(Vec3::Z * 0.27, v(1.66, 1.94, 0.06), Quat::IDENTITY, 180, 95, GOLD);
		});
	}
	q.view("orra-high", v(-42., WALK + 1.65, 42.52), v(7., 18., 38.1), 1.18);
	q.view("orra-vanes", v(3., 25., 7.), v(0., 32.1, 32.), 0.89);
}
