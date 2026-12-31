//! The old coils carry the tensile roof and the two occupied spans.
//! Keep the swept volume of the flight line clear below the deck.
use super::*;

fn rail(q: &mut Quarter, a: Vec3, b: Vec3) {
	let mid = a.midpoint(b);
	let width = (a - b).abs();
	let size = if width.x > width.z { v(width.x, 0.91, 0.17) } else { v(0.17, 0.91, width.z) };
	q.block(mid + Vec3::Y * 0.45, size, INK);
	q.block(mid + Vec3::Y * 0.99, size * v(1., 0.17, 1.), BRONZE);
}
pub(super) fn gallery(q: &mut Quarter, plan: &FoldPlan, s: f32) {
	let y = ROAD + plan.height();
	let at = |x, z| v(x * s, y, z);
	q.block(at(46.25, 0.) - Vec3::Y * 0.3, v(8.1, 0.6, 116.), SILT);
	for end in [-58., 58.] {
		rail(q, at(42.2, end), at(50.3, end));
	}
	for x in [44.8, 47.8] {
		q.block(at(x, 0.) + Vec3::Y * 0.02, v(0.12, 0.04, 116.), BRONZE);
	}
	for i in 0..9 {
		let z = 52. - 13. * i as f32;
		for x in [42.33, 50.17] {
			let gap =
				if x > 49. || i % 2 == 0 || plan.spans.contains(&(i / 2)) { 1.65 } else { 0. };
			if gap == 0. {
				rail(q, at(x, z - 6.5), at(x, z + 6.5));
			} else {
				for end in [-1., 1.] {
					let len = if (end < 0. && i == 8) || (end > 0. && i == 0) { 6. } else { 6.5 };
					rail(q, at(x, z + gap * end), at(x, z + len * end));
				}
			}
		}
		let post = at(43., z + 4.91);
		q.batter(v(post.x, (y + 6.) * 0.5, post.z), v(0.78, y + 6., 0.78), 0.61, BLACK);
		let b = at(50.25, z + 4.91) + Vec3::Y * 6.;
		q.beam(post + Vec3::Y * 6., b, 0.23, BRONZE);
		q.beam(post + Vec3::Y * 3.7, b, 0.16, BLACK);
		let lamp = post + v(1.59 * s, 3.14, 0.);
		q.beam(lamp, post + v(1.59 * s, 6., 0.), 0.08, BRONZE);
		q.cone(lamp, 0.33, 0.19, 0.81, LIGHT);
		q.cone(lamp + Vec3::Y * 0.46, 0.55, 0.13, 0.37, BRONZE);
		if i > 0 {
			let a = post + v(s * 3.49, 6., 0.);
			let dye = if i % 3 == 0 { Finish::Sailcloth.tint(0xa44932) } else { LINEN };
			q.arc_sail(a, a + Vec3::Z * 13., 6.93, 1.68, dye);
			q.arc_sail(
				a + v(-s * 3.22, 0., 0.),
				a + v(-s * 3.22, 0., 13.),
				0.24,
				1.79,
				Finish::Sailcloth.tint(0x31455c),
			);
		}
	}
}

pub(super) fn coil(q: &mut Quarter, plan: &FoldPlan, i: u8) {
	let y = ROAD + plan.height();
	let z = crossing(i);
	let rise = 16. + i as f32 * 3.65;
	let bridge = plan.spans.contains(&i);
	let base = if bridge { y } else { y + 5. };
	let w = 18.4;
	for s in [-1., 1.] {
		for end in [-1., 1.] {
			let foot = v(w * s, 0., z + end * 2.54);
			q.batter(foot + Vec3::Y * base * 0.5, v(3.2, base, 2.12), 0.62, INK);
			q.batter(foot + Vec3::Y * 2.12, v(3.65, 4.24, 2.45), 0.81, basalt(0x564c48));
			q.beam(foot + v(-1.67 * s, 3., 0.), foot + v(-s, base, 0.), 0.21, BRONZE);
		}
		q.batter(v(w * s, base - 0.65, z), v(3.42, 1.3, 6.96), 0.88, JADE);
		q.block(v(w * s, base - 1.3, z), v(3.56, 0.16, 7.08), BRONZE);
		let p = v(0., base, z + 2.54 * s);
		for (delta, width, tint) in [(0., 1.24, INK), (-1.3, 0.25, BRONZE), (-1.93, 0.11, LIGHT)] {
			q.arc(
				p,
				v(w + delta, rise + delta, width),
				Quat::IDENTITY,
				180,
				if delta == 0. { 93 } else { 99 },
				tint,
			);
		}
		// A set of taut fans leaves the centre of the arch open.
		for end in [-1., 1.] {
			for j in 0..5 {
				let a = 0.39 + 0.18 * j as f32;
				let top = p + v(end * w * a.sin(), rise * a.cos(), 0.);
				q.beam(p + v(end * (8. + 1.84 * j as f32), 0., 0.), top, 0.12, BRONZE);
			}
		}
		// The central sight ring hangs well above the walkway.
		q.torus(p + Vec3::Y * (rise - 5.19), 2.43, 0.24, Quat::from_rotation_x(FRAC_PI_2), BRONZE);
		q.beam(p + Vec3::Y * (rise - 2.76), p + Vec3::Y * rise, 0.32, BRONZE);
		q.torus(p + Vec3::Y * (rise - 5.19), 1.85, 0.096, Quat::from_rotation_x(FRAC_PI_2), LIGHT);
		if bridge {
			// Narrow approaches between the residential half-discs.
			q.block(v(31.08 * s, y - 0.24, z), v(22.24, 0.48, 2.36), SILT);
			for sign in [-1., 1.] {
				let p = v(0., y, z + sign * 1.08);
				rail(q, p + Vec3::X * 19.96 * s, p + Vec3::X * 42.2 * s);
			}
			let edge = z + s * 2.53;
			rail(q, v(-20., y, edge), v(20., y, edge));
			for x in [-19.33, 19.33] {
				rail(q, v(x, y, z + s * 1.08), v(x, y, edge));
			}
		}
	}
	if bridge {
		q.block(v(0., y - 0.44, z), v(39.92, 0.88, 5.34), SHELL);
		for s in [-1., 1.] {
			q.block(v(0., y + 0.018, z + s * 0.83), v(84.4, 0.036, 0.14), JADE);
		}
	} else {
		q.batter(v(0., base - 0.48, z), v(40., 0.96, 6.1), 0.93, BLACK);
	}
}
