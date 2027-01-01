use super::*;
const FLAT: Quat = Quat::IDENTITY;
const WASH: u32 = Finish::WornLime.tint(0xdeb077);
const FOAM: u32 = glaze(0x8cbbac);
const SPRING: u32 = Finish::Pool.tint(0x236665);

pub(super) fn build(q: &mut Quarter, w: Waterfront) {
	let s = w.hand;
	// An intake with a second, smaller throat disappearing into shadow.
	q.arc(v(0., 0.22, 3.76), v(2.28, 2.77, 0.33), Quat::IDENTITY, 180, 78, WASH);
	q.arc(v(0., 0.22, 3.96), v(1.82, 2.24, 0.13), Quat::IDENTITY, 180, 91, TILE);
	q.arc(v(0., 0.22, 3.89), v(1.69, 2.1, 0.1), Quat::IDENTITY, 180, 0, matte(0x101f27));
	let depth = if w.wet { 1.5 } else { 0.25 };
	q.block(v(0., 0.22 - depth * 0.5, 3.89), v(3.38, depth, 0.1), matte(0x101f27));
	for side in [-1., 1.] {
		q.block(v(side * 2.03, 0.22 - depth * 0.5, 3.76), v(0.5, depth, 0.33), WASH);
		q.block(v(side * 1.75, 0.22 - depth * 0.5, 3.96), v(0.15, depth, 0.13), TILE);
	}
	for i in -3..=3 {
		let x = i as f32 * 0.43;
		let h = 0.18 + 2.1 * (1. - (x / 1.7).powi(2)).sqrt();
		q.block(v(x, (h - depth) * 0.5, 4.), v(0.065, h + depth, 0.075), INK);
		q.block(v(x, 0.82, 4.), v(0.103, 0.1, 0.09), BRONZE);
	}
	if !w.wet {
		q.block(v(0., -0.1, 6.78), v(5.24, 0.13, 6.5), SPRING);
		// The submerged lip and interrupted brass gauge belong to a
		// collecting shaft below the houses, visible from both galleries.
		let p = v(0., 0., 6.97);
		q.torus(p, 2.15, 0.21, FLAT, TIDE);
		q.torus(p + Vec3::Y * 0.13, 2.14, 0.092, FLAT, FOAM);
		q.cylinder(p, 1.98, 0.08, Finish::Pool.tint(0x102f3a));
		for i in 0..12 {
			let a = TAU * i as f32 / 12.;
			let at = p + Quat::from_rotation_y(a) * v(0., 0.22, 2.14);
			q.rot(
				at,
				v(0.05, 0.045, if i % 3 == 0 { 0.38 } else { 0.17 }),
				Quat::from_rotation_y(a),
				GOLD,
			);
		}
		q.cylinder(v(0., 2.89, 6.97), 1.22, 0.23, INK);
		q.torus(v(0., 2.76, 6.97), 1.11, 0.055, FLAT, GOLD);
		for x in [-0.32, 0.32] {
			q.cylinder(v(x, 1.7, 6.97), 0.02, 2.32, BRONZE);
		}
		q.cone(v(0., 0.53, 6.97), 0.29, 0.39, 0.46, BRONZE);
		q.cylinder(v(0., 0.76, 6.97), 0.34, 0.021, SPRING);
	}
	for side in [-1., 1.] {
		// A continuous reading of the tide, down the face of both piers.
		for i in 0..9 {
			q.block(
				v(side * 2.57, 0.15 + i as f32 * 0.17, 9.68),
				v(0.058, 0.045, if i % 4 == 0 { 0.35 } else { 0.15 }),
				if i % 4 == 0 { GOLD } else { FOAM },
			);
		}
		for z in [1.82, 8.87] {
			let p = v(3.83 * side, 2.43, z);
			q.cylinder(p + Vec3::Y * 0.43, 0.024, 0.75, DARK);
			q.cylinder(p, 0.126, 0.39, AMBER);
			for y in [-0.21, 0.21] {
				q.cylinder(p + y * Vec3::Y, 0.16, 0.072, BRONZE);
			}
		}
		// Recessed seats for the back passage.
		q.block(v(3.52 * side, 0.23, 0.98), v(3.31, 0.46, 0.55), TIDE);
		q.block(v(3.52 * side, 0.49, 0.98), v(3.38, 0.1, 0.61), WOOD);
	}
	q.light(v(0., 1.9, 5.1), 0x70cbc0, 470., 5.6);
	q.light(v(5.68 * s, 2.12, 6.4), 0xffbc76, 390., 4.7);
	q.group(Detail::Fittings, |q| {
		kitchen(q, s);
		stores(q, -s);
	});
	if w.wet {
		derrick(q, -s)
	} else {
		catchment(q, s)
	}
}

fn kitchen(q: &mut Quarter, s: f32) {
	let x = s * 6.64;
	q.block(v(x, 0.42, 6.37), v(1.04, 0.84, 4.54), TILE);
	q.block(v(x, 0.88, 6.37), v(1.18, 0.12, 4.68), WOOD);
	for i in 0..5 {
		let z = 4.58 + i as f32 * 0.89;
		q.block(
			v(6.096 * s, 0.43, z),
			v(0.08, 0.67, 0.81),
			if i == 2 { DARK } else { wood(0x835136) },
		);
		q.block(v(6.046 * s, 0.68, z), v(0.037, 0.045, 0.23), BRONZE);
	}
	q.block(v(x, 0.83, 6.37), v(1.19, 0.029, 4.67), BRONZE);
	q.block(v(6.98 * s, 1.72, 6.36), v(0.48, 0.09, 4.35), DARK);
	for i in 0..8 {
		let z = 4.56 + i as f32 * 0.51;
		let c = [FOAM, BRONZE, WASH, TILE][i % 4];
		let h = [0.29, 0.19, 0.38][i % 3];
		q.cone(v(6.98 * s, 1.765 + h * 0.5, z), 0.11, 0.176, h, c);
		q.cylinder(v(6.98 * s, 1.79 + h, z), 0.123, 0.055, c);
	}
	let h = SeededHash::new(57);
	for (z, t) in [(4.86, 0), (6.62, 1), (7.55, 0)] {
		q.section(v(x, 0.94, z), s * FRAC_PI_2, |q| shop::stock(q, Vec3::ZERO, t, h));
	}
	q.cylinder(v(x, 1., 5.71), 0.36, 0.12, INK);
	q.cylinder(v(x, 1.07, 5.71), 0.3, 0.04, AMBER);
	q.cone(v(x, 1.26, 5.71), 0.25, 0.345, 0.34, BRONZE);
	q.torus(v(x, 1.446, 5.71), 0.34, 0.024, FLAT, GOLD);
	q.cylinder(v(x, 1.411, 5.71), 0.323, 0.026, matte(0x912f1e));
}

fn stores(q: &mut Quarter, s: f32) {
	for i in 0..4 {
		let p = v(6.47 * s, 0., 4.68 + i as f32 * 1.25);
		q.cone(p + Vec3::Y * 0.52, 0.42, 0.52, 1.04, if i % 2 == 0 { WOOD } else { DARK });
		for h in [0.13, 0.85, 1.03] {
			q.cylinder(p + Vec3::Y * h, 0.44 + 0.1 * h, 0.065, INK);
		}
		q.cylinder(p + Vec3::Y * 1.08, 0.48, 0.045, WOOD);
	}
}

fn derrick(q: &mut Quarter, s: f32) {
	let base = v(7.84 * s, 0., 9.96);
	let end = base + v(-1.8 * s, 5.11, 3.14);
	q.cylinder(base + Vec3::Y * 0.53, 0.55, 1.06, TIDE);
	q.cylinder(base + Vec3::Y * 3., 0.25, 5., DARK);
	for h in [0.85, 1.16, 3.01, 5.23] {
		q.cylinder(base + h * Vec3::Y, 0.324, 0.18, BRONZE);
	}
	q.beam(base + 4.28 * Vec3::Y, end, 0.32, WOOD);
	q.beam(base + 2.18 * Vec3::Y, end.lerp(base + 4.28 * Vec3::Y, 0.27), 0.225, DARK);
	q.beam(base + 5.48 * Vec3::Y, end, 0.064, INK);
	q.torus(end, 0.37, 0.061, Quat::from_rotation_z(FRAC_PI_2), GOLD);
	for i in [-1., 1.] {
		q.beam(end + v(i * 0.17, 0., 0.), end + v(i * 0.28, -3.62, 0.), 0.037, INK);
	}
	q.block(end - 3.93 * Vec3::Y, v(0.72, 0.67, 0.83), WOOD);
	for dy in [3.65, 4.18] {
		q.block(end - dy * Vec3::Y, v(0.75, 0.063, 0.85), BRONZE);
	}
}

fn catchment(q: &mut Quarter, s: f32) {
	// Paired rain cloths drain from the eaves to a single copper collector.
	for hand in [-1., 1.] {
		let a = v(hand * 6.55, 8.45, 9.16);
		let b = v(s * 0.66, 6.51, 10.03);
		q.beam(a - v(0., 4.85, 0.), a, 0.135, DARK);
		q.arc_sail(
			a,
			b,
			1.65,
			0.47,
			Finish::Sailcloth.tint(if hand == s { 0xb86a38 } else { 0xd29350 }),
		);
	}
	let p = v(s * 0.66, 0., 10.);
	q.cylinder(p + Vec3::Y * 5.05, 0.115, 3., TILE);
	q.cone(p + Vec3::Y * 6.29, 0.135, 0.67, 0.5, BRONZE);
	q.torus(p + Vec3::Y * 6.56, 0.68, 0.041, FLAT, GOLD);
	q.cylinder(p + Vec3::Y * 1.59, 0.048, 3.2, BRONZE);
	q.cone(p + Vec3::Y * 0.29, 0.12, 0.064, 0.45, TILE);
}

// The blind stair wall is also the outside face of the landing.
// Slatted bronze vents sit in deep ceramic surrounds below the sill.
pub(super) fn screens(q: &mut Quarter, s: f32, z: f32, b: f32) {
	q.group(Detail::Facade, |q| {
		let outer = 2.12 + 2. * b;
		let x = s * (2.12 + b);
		for side in [-1., 1.] {
			let face = z + 2.49 * side;
			q.block(v(x, STREET + 0.33, face), v(2. * b, 0.66, 0.085), TIDE);
			q.block(v(x, STREET + FLOOR, face), v(2. * b + 0.13, 0.18, 0.2), DARK);
			q.block(v(x, STREET + FLOOR + 0.13, face), v(2. * b + 0.16, 0.07, 0.23), BRONZE);
			let center = v(x, STREET + 1.74, face);
			q.block(center, v(2.93, 1.3, 0.12), TILE);
			q.block(center + Vec3::Z * side * 0.07, v(2.72, 1.14, 0.083), INK);
			for i in -5..=5 {
				q.rot(
					center + v(i as f32 * 0.233, 0., side * 0.18),
					v(0.086, 1.19, 0.18),
					Quat::from_rotation_y(side * 0.55),
					BRONZE,
				);
			}
			q.block(center + v(0., 0.82, side * 0.18), v(3.12, 0.15, 0.61), TILE);
			for i in [-1., 1.] {
				q.block(v(x + i * (b - 0.13), STREET + 1.71, face), v(0.23, 3.42, 0.18), DARK);
			}
			q.block(
				v((outer + 0.12) * s, STREET + 2.38, z + side * 2.27),
				v(0.28, 4.76, 0.26),
				DARK,
			);
		}
		q.block(v(outer * s, STREET + 0.33, z), v(0.19, 0.66, 4.96), TIDE);
		q.block(v(outer * s, STREET + FLOOR, z), v(0.21, 0.17, 5.02), TILE);
		q.section(v(s * outer, STREET + 3.62, z), s * FRAC_PI_2, |q| {
			let center = v(0., 0., 0.06);
			q.torus(center, 1.13, 0.14, Quat::from_rotation_x(FRAC_PI_2), TILE);
			q.torus(center + 0.08 * Vec3::Z, 1., 0.044, Quat::from_rotation_x(FRAC_PI_2), GOLD);
			q.arc(center, v(0.99, 0.99, 0.12), Quat::IDENTITY, 360, 0, INK);
			for i in -3..=3 {
				let y = i as f32 * 0.235;
				q.block(v(0., y, 0.14), v(1.96 * (1. - y * y).sqrt(), 0.088, 0.17), BRONZE);
			}
		});
	});
}
