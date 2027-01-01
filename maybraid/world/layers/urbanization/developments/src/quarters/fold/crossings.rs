//! Two of four pairs of field blades carry the occupied spans.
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
		q.section(post + Vec3::Y * 1.88, if s < 0. { PI } else { 0. }, |q| {
			shell(q, FoldSkin::Brace, Vec3::ZERO, v(7.25, 4.09, 1.), SHELL);
			shell(q, FoldSkin::Brace, v(0., 0.09, 0.32), v(7.25, 4.09, 0.31), BRONZE);
		});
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
	let bridge = plan.spans.contains(&i);
	let height = y + 18. + 5.6 * i as f32 + 7. * plan.hash(28 + i).unit(2);
	let lead = if plan.hash(28 + i).unit(4) < 0.5 { 1. } else { -1. };
	for s in [-1., 1.] {
		// The taller prong changes bank by seed. Each blade passes the
		// nose of its partner on the other side of the flight line.
		let yaw = if s < 0. { PI } else { 0. };
		let rise = if lead == s { height } else { height * 0.79 };
		q.section(v(0., 0., z), yaw, |q| {
			let scale = v(1., rise, 1.);
			for (profile, tint) in [
				(FoldSkin::Vane, if bridge { SHELL } else { INK }),
				(FoldSkin::Return, JADE),
				(FoldSkin::Conductor, LIGHT),
				(FoldSkin::Edge, BRONZE),
			] {
				shell(q, profile, Vec3::ZERO, scale, tint);
			}
			let foot = v(12.85, 0., 2.7);
			q.batter(foot + Vec3::Y * 1.66, v(5.64, 3.32, 3.56), 0.81, basalt(0x434551));
			q.batter(foot + Vec3::Y * 3.31, v(4.58, 0.26, 2.95), 0.93, BRONZE);
			// Spacers tie the two windings together.
			for j in 1..=6 {
				let t = j as f32 / 8.;
				let edge = |skin: FoldSkin| {
					let r = skin.section(t);
					r[0].midpoint(r[2]) * scale
				};
				q.beam(edge(FoldSkin::Vane), edge(FoldSkin::Return), 0.34, BRONZE);
			}
			if bridge {
				let mount = FoldSkin::Vane.section(y / rise);
				let x = mount[0].midpoint(mount[2]).x;
				q.beam(v(x, y - 0.62, 1.79), v(x, y - 0.62, 4.), 1.04, BLACK);
			}
		});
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
		let at = v(0., y, z);
		shell(q, FoldSkin::Bridge, at, v(20., 1.36, 3.28), INK);
		q.block(v(0., y - 0.115, z), v(39.92, 0.23, 5.34), SHELL);
		for s in [-1., 1.] {
			q.block(v(0., y + 0.018, z + s * 0.83), v(84.4, 0.036, 0.14), JADE);
			q.block(v(0., y - 0.19, z + s * 3.15), v(40., 0.12, 0.19), BRONZE);
		}
	}
}
