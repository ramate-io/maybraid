use super::*;

pub(super) fn fit(q: &mut Quarter, h: Home, k: SeededHash, trade: u32) {
	let (s, a, b) = (h.side, h.a, h.b);
	let tone = [0x28716a, 0x9a4130, 0x324867, 0x734155][trade as usize];
	let edge = -s * (a - 0.55);
	let turn = Quat::from_rotation_y(-s * FRAC_PI_2);
	q.group(Detail::Hall, |q| {
		// A narrow bench faces the through aisle. Both ends work independently.
		let z = if k.unit(34) < 0.5 { -0.39 } else { 0.39 };
		q.block(v(edge, 0.46, z), v(0.74, 0.92, 1.72), lacquer(tone));
		q.block(v(edge, 0.93, z), v(0.81, 0.081, 1.81), WOOD);
		q.block(v(edge + s * 0.38, 0.23, z), v(0.044, 0.063, 1.67), GOLD);
		for i in [-1., 1.] {
			q.block(v(edge, 1.45, z + 0.811 * i), v(0.62, 1., 0.068), DARK);
		}
		q.block(v(edge, 1.98, z), v(0.68, 0.11, 1.75), DARK);
		q.block(v(edge, 1.915, z), v(0.49, 0.04, 1.55), AMBER);
		for hand in [-1., 1.] {
			q.section(v(edge, 0.98, z + hand * 0.41), -s * FRAC_PI_2, |q| {
				shop::stock(q, Vec3::ZERO, trade, k)
			});
			let pos = v(hand * (a + 1.21) * 0.5, 1.06, -b - 0.35);
			q.section(pos, 0., |q| shop::stock(q, Vec3::ZERO, trade, k));
		}
		// The workshop end contains the heat source, wheel, or mixing basin.
		let rear = if z > 0. { -b + 0.6 } else { b - 0.63 };
		let p = v(edge, 0., rear);
		q.batter(p + Vec3::Y * 0.34, v(0.78, 0.68, 0.84), 0.93, basalt(0x70463a));
		q.cylinder(p + Vec3::Y * 0.71, 0.39, 0.09, GOLD);
		if trade == 1 {
			q.ball(p + Vec3::Y * 0.78, v(0.4, 0.51, 0.41), Finish::Enamel.tint(0xac5234));
			q.block(p + v(0.387 * s, 0.86, 0.), v(0.074, 0.15, 0.38), AMBER);
			q.cylinder(p + Vec3::Y * 1.84, 0.114, 1.64, DARK);
		} else {
			q.cone(
				p + Vec3::Y * 0.87,
				0.19,
				0.34,
				0.22,
				if trade == 2 { glaze(0x96ae91) } else { JADE },
			);
			q.cylinder(
				p + Vec3::Y * 0.99,
				0.30,
				0.016,
				if trade == 0 { DARK } else { glaze(0x51797b) },
			);
		}
		q.block(v(edge, FLOOR + 0.24, 0.27), v(0.82, 0.48, 2.02), DARK);
		q.block(v(edge, FLOOR + 0.54, 0.27), v(0.84, 0.14, 2.03), cloth(0xe3c298));
		q.block(v(edge, FLOOR + 0.63, 0.69), v(0.85, 0.069, 1.21), Finish::Brocade.tint(tone));
		q.ball(v(edge, FLOOR + 0.68, -0.46), v(0.36, 0.14, 0.21), cloth(0xebd7af));
		let x = -s * 1.01;
		q.block(v(x, FLOOR + 0.38, b - 0.37), v(1.61, 0.76, 0.5), WOOD);
		q.block(v(x, FLOOR + 0.78, b - 0.37), v(1.69, 0.094, 0.57), JADE);
		shop::stock(q, v(x, FLOOR + 0.83, b - 0.37), 0, k);
		q.block(
			v(-s * 0.63, FLOOR + 0.015, 0.),
			v(0.97, 0.03, 1.53),
			Finish::Brocade.tint(0xab4934),
		);
		q.rot(
			v(-s * (a - 0.16), FLOOR + 1.53, b - 0.46),
			v(0.64, 0.78, 0.074),
			turn,
			Finish::Brocade.tint(tone),
		);
		// A woven triptych hangs above the family shelf. Echo the cut
		// in the shop valance and carry its pigment through the stair.
		let base = v(x, FLOOR + 2.27, b - 0.205);
		q.block(base, v(1.91, 0.063, 0.094), DARK);
		for j in -1..=1 {
			let u = j as f32;
			let height = if j == 0 { 1.23 } else { 0.92 };
			let hook = base + Vec3::X * u * 0.49;
			q.block(
				hook - Vec3::Y * (height * 0.5),
				v(0.461, height, 0.046),
				Finish::Brocade.tint(tone),
			);
			q.block(hook - Vec3::Y * height, v(0.47, 0.044, 0.068), GOLD);
			let center = hook + v(0., -0.61 + 0.23 * u.abs(), -0.033);
			for (l, mat) in [(0.28, GOLD), (0.19, if j == 0 { glaze(0xc85930) } else { JADE })] {
				q.rot(
					center - Vec3::Z * (0.28 - l) * 0.11,
					v(l, l, 0.016),
					Quat::from_rotation_z(PI * 0.25),
					mat,
				);
			}
		}
		for i in [-1., 1.] {
			q.block(
				v(-s * 0.63 + i * 0.39, FLOOR + 0.032, 0.),
				v(0.043, 0.009, 1.51),
				cloth(0xf1b85f),
			);
		}
		for (dx, dy) in [(0., 0.), (0.31, 0.15), (-0.31, 0.15)] {
			let lamp = v(-s * 0.85 + dx, FLOOR + 2.21 + dy, 0.41);
			q.cylinder(lamp + Vec3::Y * 0.068, 0.14, 0.085, GOLD);
			q.ball(lamp, v(0.118, 0.119, 0.118), AMBER);
			q.cylinder(lamp + Vec3::Y * 0.40, 0.014, 0.65, DARK);
		}
		let wall = (a - 2.06) * s;
		for i in -2..=2 {
			let z = 0.4 + i as f32 * 0.47;
			let length = if i % 2 == 0 { 0.99 } else { 1.32 };
			q.block(
				v(wall - 0.061 * s, 2.24 - length * 0.5, z),
				v(0.033, length, 0.45),
				Finish::Brocade.tint(tone),
			);
			q.block(v(wall - 0.065 * s, 2.24 - length, z), v(0.049, 0.047, 0.45), GOLD);
		}
		q.block(v(wall - 0.069 * s, 2.24, 0.4), v(0.057, 0.083, 2.53), DARK);
		q.block(v((a - 0.17) * s, 1.37, 0.), v(0.061, 0.19, 2. * b - 0.34), JADE);
		q.block(v((a - 0.17) * s, 1.48, 0.), v(0.07, 0.028, 2. * b - 0.34), GOLD);
		if h.court >= 3. {
			let at = v(-0.67 * s + 0.77, 0., b + 1.);
			q.block(at + Vec3::Y * 0.41, v(0.54, 0.82, 1.71), DARK);
			for i in -1..=1 {
				q.section(at + v(0., 0.83, 0.55 * i as f32), FRAC_PI_2, |q| {
					shop::stock(q, Vec3::ZERO, trade, k)
				});
			}
		}
	});
}
