use super::*;

pub(super) fn procession(q: &mut Quarter) {
	q.block(v(0., 0.002, -18.), v(6.55, 0.04, 56.), Finish::Pavers.tint(0xb87352));
	q.block(v(0., 1.175, 31.), v(47., 2.35, 31.), flagstone(0x9d6c51));
	for j in 0..14 {
		let h = 2.35 * (j + 1) as f32 / 14.;
		let z = 10.18 + (j as f32 + 0.5) * 0.38;
		q.block(v(0., h * 0.5, z), v(19.4, h, 0.38), flagstone(0xe3bb85));
		for s in [-1., 1.] {
			q.block(v(s * 3.89, h + 0.006, z), v(0.74, 0.016, 0.38), JADE);
		}
	}
	for s in [-1., 1.] {
		q.block(v(s * 3.89, 2.35, 17.65), v(0.74, 0.04, 4.32), JADE);
		for x in [12., 20.] {
			q.trees.push(v(s * x, 2.35, 17.4));
		}
	}
}

fn race(q: &mut Quarter, x: f32, lo: f32, hi: f32) {
	let p = v(x, 0., (lo + hi) * 0.5);
	q.block(p + Vec3::Y * 0.037, v(1.18, 0.09, hi - lo), WATER);
	for s in [-1., 1.] {
		q.block(p + v(0.62 * s, 0.061, 0.), v(0.16, 0.158, hi - lo), JADE);
		q.block(p + v(0.55 * s, 0.128, 0.), v(0.036, 0.035, hi - lo), GOLD);
	}
}

fn crossing(q: &mut Quarter, x: f32, z: f32) {
	q.block(v(x, 0.07, z), v(1.66, 0.18, 2.35), flagstone(0xe3ba89));
	for s in [-1., 1.] {
		q.block(v(x, 0.16, z + s * 1.06), v(1.63, 0.023, 0.09), GOLD);
	}
}

pub(super) fn bank(q: &mut Quarter, b: Bank) {
	let s = b.sign;
	let cut = b.cut();
	let sluice = 26. + b.head * 0.55;
	race(q, s * 3.89, -46., 10.18);
	race(q, s * sluice, -46., 40.);
	// Water turns under the footpath and emerges in the cross street.
	let start = 4.6;
	let end = sluice - 0.69;
	q.block(v(s * (start + end) * 0.5, 0.025, cut + 1.59), v(end - start, 0.11, 0.73), WATER);
	for z in [cut + 1.18, cut + 2.] {
		q.block(v(s * (start + end) * 0.5, 0.04, z), v(end - start, 0.14, 0.14), JADE);
	}
	let grade = 27.35;
	for i in 0..b.steps {
		let h = (i + 1) as f32 * 0.16;
		q.block(
			v(s * (grade + (i as f32 + 0.5) * 0.33), h * 0.5, -3.),
			v(0.33, h, 86.),
			flagstone(0xce9f73),
		);
	}
	let edge = grade + 0.33 * b.steps as f32;
	q.block(
		v(s * (edge + 47.) * 0.5, b.level() * 0.5, -3.),
		v(47. - edge, b.level(), 86.),
		flagstone(0xc39c71),
	);
	for i in 0..9 {
		let z = b.z(i);
		crossing(q, s * sluice, z);
		if i < 6 {
			crossing(q, s * 3.89, z);
		}
	}
	for x in [3.89, sluice] {
		crossing(q, s * x, cut);
	}
	for i in b.bridges {
		let left = b.position(false, i).x.abs() + 6.72;
		let right = b.position(true, i).x.abs() - 8.52;
		let z = b.z(i);
		let foot = 26.62;
		let landing = foot + b.steps as f32 * 0.35;
		for (a, end, y) in [(left, foot, RISE), (landing, right, RISE + b.level())] {
			q.block(
				v(s * (a + end) * 0.5, y - 0.18, z),
				v(end - a, 0.36, 2.08),
				flagstone(0xe6ba89),
			);
		}
		for j in 0..b.steps {
			let y = RISE + 0.16 * (j + 1) as f32;
			q.block(
				v(s * (foot + 0.35 * (j as f32 + 0.5)), y - 0.24, z),
				v(0.35, 0.48, 2.08),
				JADE,
			);
		}
		for side in [-1., 1.] {
			let p = |x, y| v(s * x, y, z + 0.99 * side);
			let a = p(left, RISE);
			let d = p(right, RISE + b.level());
			q.beam(a - Vec3::Y * 0.37, d - Vec3::Y * 0.37, 0.26, INK);
			q.beam(a + Vec3::Y * 0.99, d + Vec3::Y * 0.99, 0.095, GOLD);
			for k in 0..=4 {
				let at = a.lerp(d, k as f32 * 0.25);
				q.beam(at - Vec3::Y * 0.39, at + Vec3::Y, 0.14, JADE);
			}
		}
	}
	if s < 0. {
		let z = b.z(b.bridges[0]);
		q.view("orra-bridge", v(-23.99, RISE + 1.6, z), v(-31., RISE + 2.05, z - 0.94), 1.34);
	}
	// The balcony crosses the branch canal, joining both runs of houses.
	// Other breaks are closed by the end rails of the row.
	for outer in [true, false] {
		let at = b.position(outer, 0);
		let y = at.y + RISE;
		let x = at.x - s * 7.55;
		q.block(v(x, y - 0.13, cut), v(1.99, 0.26, GAP), INK);
		for j in [-1., 1.] {
			house::rail(q, v(x + 0.91 * j, y, cut), GAP);
		}
		for (i, t) in [(0, -1.), (if outer { 8 } else { 5 }, 1.)] {
			q.block(v(x, y + 0.49, b.z(i) + t * 4.02), v(1.88, 0.98, 0.14), JADE);
		}
	}
	// A fabric arcade spans the alley between the two eaves.
	for i in [0, 2, 4] {
		let z = b.z(i);
		let a = b.position(false, i) + v(s * 6.62, 6.7, 0.);
		let end = b.position(true, i) - v(s * 8.29, -6.89, 0.);
		for j in [-1., 0., 1.] {
			let shift = Vec3::Z * j * 1.67;
			q.arc_sail(
				a + shift,
				end + shift,
				1.72,
				1.53 + 0.31 * j,
				Finish::Sailcloth.tint(if j == 0. { 0xa34b36 } else { 0xe5bc7c }),
			);
			q.beam(a + shift, end + shift, 0.055, GOLD);
		}
		q.trees.push(v(46.3 * s, b.level(), z));
	}
	for i in [0, 5] {
		let p = v(s * 5.79, 0., b.z(i) + 3.48);
		q.cylinder(p + Vec3::Y * 0.24, 0.8, 0.48, JADE);
		q.torus(p + Vec3::Y * 0.49, 0.78, 0.06, Quat::IDENTITY, GOLD);
		q.trees.push(p + Vec3::Y * 0.49);
	}
	for z in [-45., cut - 1.74, 10.] {
		let x = 5.36 * s;
		let pivot = v(x, 4.3, z);
		q.batter(pivot - Vec3::Y * 2.15, v(0.54, 4.3, 0.68), 0.58, INK);
		q.beam(pivot, pivot + v(1.04 * s, 1.25, 0.), 0.18, GOLD);
		q.arc_sail(
			pivot + v(1.01 * s, 1.21, 0.),
			pivot + v(0., -2.4, 0.),
			1.16,
			0.49,
			Finish::Sailcloth.tint(0x9d412f),
		);
		q.torus(pivot, 0.47, 0.079, Quat::from_rotation_x(FRAC_PI_2), GOLD);
	}
	if s > 0. {
		q.view("orra-branch", v(s * 24., 2.1, cut - 6.), v(29., 3.7, cut + 4.), 1.2);
		q.view("orra-cross", v(5., 1.63, cut), v(20., 3., cut), 1.19);
	}
}
