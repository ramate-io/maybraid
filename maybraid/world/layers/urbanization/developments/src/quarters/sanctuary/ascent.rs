use super::*;
// Six flights meet the old rock terraces at four-metre intervals. The
// 1.2 m landings separate runs of 22 steps with 37 cm treads.
pub(super) fn stair(q: &mut Quarter, hash: SeededHash) {
	let mut front = 68.44;
	for flight in 0..6 {
		let w = 8.4 - 0.66 * flight as f32;
		let base = 4. * flight as f32;
		let center = front - 4.07;
		q.block(v(0., (base + 0.01) / 2., center), v(w * 2., base + 0.01, 8.14), ashlar(0xba8160));
		for step in 0..22 {
			let y = base + (4. / 22.) * (step + 1) as f32;
			let z = front - (step as f32 + 0.5) * 0.37;
			let joint = hash.unit(1401 + flight * 22 + step);
			// Long honed slabs, with a recessed riser under the overhang.
			q.block(
				v(0., (base + y - 0.08) * 0.5, z),
				v(w * 2., y - base - 0.08, 0.37),
				vein(0xd6ad84),
			);
			// The meridian is set into both faces of each step. From below
			// only the vertical returns are visible. The mosaic flares
			// at every fifth mark, counting off the ascent.
			let mark = step % 5 == 4;
			let width = if mark { 1.54 } else { 1.08 };
			let inlay = if mark { tessera(0x1e786e) } else { BLUE };
			q.block(v(0., y - 0.095, z + 0.167), v(width, 0.21, 0.061), inlay);
			q.block(v(0., y + 0.005, z), v(width, 0.013, 0.371), inlay);
			let cut = (joint - 0.5) * 1.2;
			for side in [-1., 1.] {
				let length = w - cut * side;
				let c = if side * cut > 0. { 0xe5c399 } else { 0xdec094 };
				q.block(
					v(cut + side * length * 0.5, y - 0.04, z + 0.011),
					v(length - 0.008, 0.08, 0.392),
					vein(c),
				);
				q.block(v(side * 0.44, y + 0.012, z + 0.011), v(0.079, 0.017, 0.392), LIP);
				q.block(v(side * 0.44, y - 0.094, z + 0.194), v(0.079, 0.21, 0.018), LIP);
			}
		}
		for s in [-1., 1.] {
			let x = s * (w + 0.42);
			let slope = Quat::from_rotation_x(4.0_f32.atan2(8.14));
			let a = v(x, base + 2., center);
			// Revet the flights with tall basalt buttresses. The cap returns
			// along the landing at the actual height of the next flight.
			for i in 0..4 {
				let h = base + i as f32 + 1.;
				q.block(v(x, h * 0.5, front - 1.0175 - 2.035 * i as f32), v(0.86, h, 2.035), SHADE);
			}
			for (dy, width, depth, finish) in [
				(0.49, 0.94, 0.77, vein(0xc9895b)),
				(0.87, 0.96, 0.16, BLUE),
				(0.99, 1.02, 0.09, LIP),
			] {
				q.rot(a + Vec3::Y * dy, v(width, depth, 9.07), slope, finish);
			}
		}
		front -= 8.14;
		if flight < 5 {
			let y = base + 4.;
			q.block(v(0., y * 0.5, front - 0.6), v(w * 2., y, 1.2), flagstone(IVORY));
			q.block(v(0., y + 0.004, front - 0.6), v(1.54, 0.012, 1.2), BLUE);
			for s in [-1., 1.] {
				q.block(v(s * 0.44, y + 0.012, front - 0.6), v(0.079, 0.017, 1.2), LIP);
				let p = v(s * (w + 0.1), 0., front - 0.6);
				let height = y + 2.4;
				q.batter(
					p + Vec3::Y * (height / 2.),
					v(2.24, height, 1.62),
					0.74,
					ashlar(0xaa7454),
				);
				q.block(p + Vec3::Y * (height - 0.8), v(1.72, 1.04, 1.67), BLUE);
				q.block(p + Vec3::Y * (height - 0.16), v(1.78, 0.085, 1.69), LIP);
				q.block(p + Vec3::Y * height, v(1.84, 0.15, 1.79), vein(IVORY));
				// Shallow hoods shelter the lights and open towards the route.
				q.arc(
					p + Vec3::Y * (height + 0.06),
					v(0.79, 1.08, 0.94),
					Quat::IDENTITY,
					180,
					76,
					OXIDE,
				);
				q.beam(p + v(0., height + 0.52, 0.), p + Vec3::Y * (height + 0.94), 0.065, LIP);
				q.cone(p + Vec3::Y * (height + 0.5), 0.134, 0.084, 0.45, glow(0xffb55a));
				q.block(p + v(-s * 0.87, height - 0.79, 0.), v(0.09, 0.54, 0.21), glow(0xffb55a));
			}
			front -= 1.2;
		}
	}
}

// Horizontal arcs face +Z at zero yaw. Split full circles into two
// half shells to keep the same template for floors and lining.
pub(super) fn sector(
	q: &mut Quarter,
	y: f32,
	depth: f32,
	r: f32,
	inner: u8,
	angle: f32,
	span: u16,
	finish: u32,
) {
	q.arc(
		Vec3::Y * y,
		v(r, r, depth),
		Quat::from_rotation_y(angle.to_radians()) * Quat::from_rotation_x(FRAC_PI_2),
		span,
		inner,
		finish,
	);
}
pub(super) fn ring(q: &mut Quarter, y: f32, h: f32, r: f32, inner: u8, c: u32) {
	for a in [90., -90.] {
		sector(q, y, h, r, inner, a, 180, c);
	}
}

// A radial landing faces the door on every turn. Put the leading
// edge of each tread at its true rise, with no double-height risers.
pub(super) fn flight(q: &mut Quarter, base: f32, large: bool) {
	let (count, angle, r, inner, height) =
		if large { (48, 6, 5.8, 58, 8.) } else { (20, 15, 3.6, 53, 3.6) };
	let gap = 360 - count * angle;
	let rise = height / count as f32;
	sector(q, base - 0.13, 0.26, r, inner, 0., gap, flagstone(0xd5ab83));
	for j in 0..count {
		let yaw = (gap as f32 * 0.5) + (j as f32 + 0.5) * angle as f32;
		let y = base + (j + 1) as f32 * rise;
		sector(
			q,
			y - 0.128,
			0.256,
			r,
			inner,
			yaw,
			angle,
			if j % 6 == 5 { vein(0xe7c69d) } else { ashlar(0xc89870) },
		);
		if large {
			for (radius, tint) in [(3.54, BLUE), (5.8, OXIDE)] {
				sector(q, y + 0.23, 0.51, radius, 96, yaw, angle, tint);
				sector(q, y + 0.77, 0.073, radius, 96, yaw, angle, LIP);
				if j % 2 == 0 {
					q.cylinder(
						Quat::from_rotation_y(yaw.to_radians()) * v(0., y + 0.61, radius * 0.98),
						0.045,
						0.43,
						LIP,
					);
				}
			}
		} else {
			sector(q, y + 0.31, 0.64, 2.04, 94, yaw, angle, OXIDE);
		}
	}
}
pub(super) fn hollow(q: &mut Quarter, hash: SeededHash) {
	// The two slits continue through both courses. Keep the axial
	// buttress at the front that takes the weight of the outer stair.
	for i in 0..6 {
		let y = i as f32 * 4.;
		let r = 31. - i as f32 * 3.6;
		let inner = (((16. - 0.52 * i as f32).min(r - 0.52)) / r * 100.).round() as u8;
		let wall = Finish::Outcrop.tint(ASH[(i + 1) % 5]);
		if i < 2 {
			sector(q, y + 2., 4., r, inner, 0., 50, wall);
			sector(q, y + 2., 4., r, inner, 180., 282, wall);
		} else {
			ring(q, y + 2., 4., r, inner, wall);
		}
		ring(q, y + 3.76, 0.48, r + 0.16, inner, ashlar(0xca9369));
		q.torus(v(0., y + 3.61, 0.), r + 0.18, 0.16, Quat::IDENTITY, basalt(0x694643));
		let count = 41 - i * 4;
		for j in 0..count {
			let yaw = TAU * j as f32 / count as f32;
			let dir = v(yaw.sin(), 0., yaw.cos());
			if dir.z > 0. && (dir.x.abs() * r < 10. || (i < 2 && dir.x.abs() < 0.74)) {
				continue;
			}
			let k = hash.unit((211 * i + j) as u32);
			q.rock(
				dir * (r - 0.42) + Vec3::Y * (y + 1.3),
				v(1.65 + k, 2.05 + k * 1.32, 1.7 + k),
				Quat::from_rotation_y(yaw) * Quat::from_rotation_x(0.28 + k * 0.24),
				basalt(ASH[(k * 4.99) as usize]),
			);
		}
	}
	for sign in [-1., 1.] {
		q.section(Vec3::ZERO, sign * 32_f32.to_radians(), |q| {
			q.block(v(0., 0.033, 24.), v(3.08, 0.066, 21.), flagstone(0xb98a70));
			for i in 0..4 {
				let z = 31.4 - i as f32 * 4.7;
				let w = 0.114 * z;
				let t = if i == 0 { vein(0xffdfaa) } else { ashlar(0xb98264) };
				for side in [-1., 1.] {
					let x = side * w;
					q.batter(v(x, 1.8, z), v(1., 3.6, 1.4), 0.86, t);
					q.block(v(x, 2., z + 0.71), v(0.12, 3.07, 0.08), LIP);
					q.block(v(0.68 * side, 0.075, z - 1.8), v(0.08, 0.021, 4.7), LIP);
				}
				q.arc(v(0., 3.6, z), v(w + 0.47, 3.66, 1.41), Quat::IDENTITY, 180, 78, t);
				q.arc(v(0., 3.6, z + 0.6), v(w + 0.15, 3.39, 0.26), Quat::IDENTITY, 180, 94, OXIDE);
				q.light(v(0., 3.8, z - 0.22), 0xffbf7c, 8200., 6.);
			}
		});
	}
	// Cool, stepped galleries admitting light from the top. The three
	// wraps touch a broad public landing at each eight-metre interval.
	for i in 0..3 {
		let y = i as f32 * 8.;
		flight(q, y, true);
		if i > 0 {
			ring(q, y - 0.21, 0.42, 14., 41, flagstone(0xb37453));
			ring(q, y - 0.48, 0.14, 14., 41, BLUE);
			sector(q, y + 0.39, 0.8, 6.02, 96, 180., 287, OXIDE);
			sector(q, y + 0.81, 0.08, 6.07, 95, 180., 287, LIP);
		}
		for j in 0..12 {
			let a = (j as f32 + 0.5) * TAU / 12.;
			q.section(Vec3::ZERO, a, |q| {
				let z = 10.14;
				q.batter(v(0., y + 3.91, z), v(1.04, 7.84, 1.35), 0.6, vein(0xe9c193));
				q.block(v(0., y + 3.87, z - 0.69), v(0.14, 7.55, 0.11), OXIDE);
				q.block(v(0., y + 6.09, z - 0.76), v(0.062, 2.1, 0.05), glow(0xffca80));
				q.block(v(0., y + 7.58, z), v(2.05, 0.46, 2.03), LIP);
			});
		}
		q.light(v(0., y + 5., 0.), 0xffda96, 47000., 14.);
	}
	sector(q, COURT - 0.13, 0.26, 5.8, 58, 0., 72, flagstone(0xd5ab83));
	// A hanging lens suspended in the well above its reflection.
	q.cylinder(Vec3::Y * 0.075, 3.11, 0.15, OXIDE);
	q.cylinder(Vec3::Y * 0.153, 2.92, 0.03, Finish::Pool.tint(0x2a6e70));
	for a in [0., 2.0944, 4.1888] {
		let rot = Quat::from_rotation_y(a);
		q.beam(rot * v(0., 5.9, 1.79), rot * v(0., 27.8, 2.74), 0.044, LIP);
	}
	q.torus(Vec3::Y * 27.8, 2.74, 0.18, Quat::IDENTITY, LIP);
	for s in [-1., 1.] {
		q.beam(v(s * 2.2, 27.8, -1.62), v(s * 3.8, 34.47, -5.), 0.155, OXIDE);
	}
	q.ball(Vec3::Y * 5.91, v(1.86, 1.77, 1.86), glow(0xffb354));
	for (y, r) in [(5.5, 2.22), (5.92, 2.72), (6.34, 2.22)] {
		q.torus(Vec3::Y * y, r, 0.082, Quat::IDENTITY, LIP);
	}
	for (y, r) in [(0., 13.4), (8., 12.35), (16., 12.16)] {
		for i in -2i32..=2 {
			let yaw = PI + i as f32 * PI / 6.;
			q.section(v(0., y, 0.), yaw, |q| {
				chamber(q, r, i == 0, (i + 2) as u32 + y as u32, hash)
			});
		}
	}
	q.view("sun-well", v(0., 1.62, 9.75), v(-0.8, 6.4, 0.), 1.46);
	q.view("sun-library", v(0.64, 1.62, -10.48), v(-0.34, 1.66, -14.), 1.38);
	q.view("sun-tunnel", v(17.73, 1.686, 28.38), v(8.48, 3., 13.57), 1.14);
	q.view("sun-turn", v(0., 9.62, 8.), v(-1., 11., -2.), 1.48);
}
fn chamber(q: &mut Quarter, r: f32, library: bool, id: u32, hash: SeededHash) {
	let end = r + 1.65;
	let w = 2.58;
	let c = Finish::WornLime.tint(0xe5af83);
	for side in [-1., 1.] {
		q.block(v(side * w, 2.42, (end + 10.) / 2.), v(0.38, 4.84, end - 10.), c);
		q.block(v(side * 1.98, 1.56, 10.2), v(1.25, 3.12, 0.42), ashlar(0xd19766));
		q.block(v(side * 1.3, 1.53, 9.93), v(0.097, 3.06, 0.15), LIP);
	}
	q.block(v(0., 4., 10.2), v(5.3, 1.8, 0.42), c);
	q.block(v(0., 2.4, end), v(5.22, 4.8, 0.28), OXIDE);
	q.block(v(0., 4.8, (end + 10.) / 2.), v(5.21, 0.22, end - 10.), c);
	q.light(v(0., 3.38, r - 0.51), 0xffbc7b, 3800., 5.);
	q.group(Detail::Workroom, |q| {
		if library || hash.unit(id + 7612) < 0.43 {
			for x in [-2.21, 2.21] {
				q.block(v(x, 2.15, end - 0.73), v(0.18, 4.3, 0.32), wood(0x643928));
				q.block(v(x, 2.15, end - 0.92), v(0.05, 3.9, 0.04), glow(0xffc885));
			}
			for i in 0..5 {
				let y = 0.58 + 0.69 * i as f32;
				q.block(v(0., y, end - 0.39), v(4.58, 0.09, 0.52), wood(0x694537));
				for k in -3..=3 {
					let h = 0.24 + 0.31 * hash.unit(id * 172 + i * 9 + (k + 3) as u32);
					let at = v(k as f32 * 0.59, y + h * 0.5 + 0.04, end - 0.39);
					let binding = match (k + 3 + i as i32) % 4 {
						0 => wood(0xa04729),
						1 => cloth(0xe0bd75),
						2 => cloth(0x33595c),
						_ => wood(0x794631),
					};
					q.block(at, v(0.47, h, 0.4), binding);
					if library {
						for dx in [-0.14, 0.11] {
							q.block(at + v(dx, 0., -0.21), v(0.028, h, 0.035), LIP);
						}
						q.block(at + v(0., 0., -0.218), v(0.16, 0.068, 0.025), cloth(IVORY));
					}
				}
			}
			if library {
				q.section(v(0., 0., r - 0.04), 0., |q| {
					furniture::table(q);
					furniture::scrolls(q);
				});
			}
		} else {
			for side in [-1., 1.] {
				q.block(v(side * 1.72, 0.21, r), v(1.14, 0.42, 2.2), wood(0x753e2c));
				q.block(v(side * 1.72, 0.53, r), v(1.16, 0.22, 2.23), cloth(IVORY));
				q.block(v(side * 1.72, 0.66, r - 0.44), v(1.2, 0.08, 1.24), cloth(0x2e665e));
			}
		}
		q.block(v(0., 3.42, end - 0.19), v(4.22, 0.064, 0.05), glow(0xffd99c));
	});
}
