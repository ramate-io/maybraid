use super::*;
const PAVING: u32 = Finish::StreetFlags.tint(0xb59a79);
const PLANK: u32 = wood(0x916348);
const CHALK: u32 = stone(0xd6bd95);

fn rail(q: &mut Quarter, a: Vec3, b: Vec3) {
	let n = (a.distance(b) / 1.85).ceil() as usize;
	for i in 0..=n {
		let p = a.lerp(b, i as f32 / n as f32);
		q.block(p + Vec3::Y * 0.37, v(0.115, 1.08, 0.115), DARK);
		q.block(p + Vec3::Y * 0.88, v(0.155, 0.09, 0.155), BRONZE);
	}
	for (y, r, c) in [(0.44, 0.047, INK), (0.88, 0.098, PLANK)] {
		q.beam(a + y * Vec3::Y, b + y * Vec3::Y, r, c);
	}
}

fn approach(q: &mut Quarter, w: Waterfront) {
	let d = w.length();
	let y = w.start_y();
	let up = Waterfront::run(w.up());
	let down = Waterfront::run(w.down());
	let z0 = 2.25 - d;
	let flat = -down - z0 - up;
	q.block(v(0., y - 0.17, z0 - 0.75), v(2.52, 0.34, 1.5), PLANK);
	q.block(v(0., w.crest - 0.17, -down - flat * 0.5), v(2.52, 0.34, flat), PLANK);
	for (z, base, h, len) in [(z0, y, w.up(), up), (-down, w.crest, -w.down(), down)] {
		let n = (len / TREAD).round() as usize;
		for i in 0..n {
			let top = base + h * (i + 1) as f32 / n as f32;
			q.block(v(0., top - 0.25, z + TREAD * (i as f32 + 0.5)), v(2.52, 0.50, TREAD), PAVING);
		}
	}
	for s in [-1., 1.] {
		let x = s * 1.16;
		let points = [v(x, y, z0), v(x, w.crest, z0 + up), v(x, w.crest, -down), v(x, STREET, 0.)];
		for pair in points.windows(2) {
			let (a, b) = (pair[0], pair[1]);
			if b.z - a.z < 0.01 {
				continue;
			}
			rail(q, a, b);
			q.beam(a - 0.48 * Vec3::Y, b - 0.48 * Vec3::Y, 0.36, DARK);
		}
		let n = (d / 4.5).ceil() as usize;
		for j in 1..n {
			let z = -d * j as f32 / n as f32;
			let top = if z < z0 + up && up > 0. {
				y + w.up() * (z - z0) / up
			} else if z > -down {
				STREET - w.down() * z / down
			} else {
				w.crest
			} - 0.21;
			let bottom = w.bottom.min(top - 3.);
			q.block(v(x * 0.82, (top + bottom) * 0.5, z), v(0.39, top - bottom, 0.6), TIDE);
			q.block(v(x * 0.82, top - 0.29, z), v(0.54, 0.53, 0.78), STONE);
		}
	}
}

pub(super) fn build(q: &mut Quarter, w: Waterfront) {
	approach(q, w);
	// The upper cross street and a pair of straight stairs straddle
	// two workshops. A second crossing hides behind the well at z=2.
	q.block(v(0., 3.39, 5.18), v(15.6, 0.42, 10.36), PAVING);
	q.block(v(0., 1.6, 0.32), v(15.6, 3.2, 0.64), STONE);
	q.block(v(0., w.bottom * 0.5, 1.73), v(15.6, -w.bottom, 3.46), STONE);
	q.block(v(0., 1.58, 3.57), v(5.85, 3.16, 0.28), TIDE);
	for s in [-1., 1.] {
		let x = 9.08 * s;
		q.block(v(x, (STREET + w.bottom) * 0.5, 1.25), v(2.56, STREET - w.bottom, 2.5), STONE);
		rail(q, v(1.4 * s, STREET, 0.15), v(10.2 * s, STREET, 0.15));
		rail(q, v(10.2 * s, STREET, 0.18), v(10.2 * s, STREET, 2.5));
		rail(q, v(10.2 * s, STREET, 2.5), v(10.2 * s, 0., 9.5));
		rail(q, v(7.7 * s, STREET, 2.55), v(7.7 * s, STREET, 10.18));
		for i in 0..20 {
			let top = STREET - 0.18 * (i + 1) as f32;
			let z = 2.675 + 0.35 * i as f32;
			q.block(v(x, (top + w.bottom) * 0.5, z), v(2.56, top - w.bottom, 0.35), STONE);
			q.block(v(x, top - 0.057, z), v(2.48, 0.114, 0.36), CHALK);
		}
		q.block(v(x, w.bottom * 0.5, 10.75), v(2.56, -w.bottom, 2.5), STONE);
		q.block(v(5.2 * s, w.bottom * 0.5, 7.73), v(5.2, -w.bottom, 8.54), STONE);
		q.block(v(5.2 * s, -0.13, 12.), v(5.21, 0.26, 0.24), CHALK);
		q.block(v(5.2 * s, -0.72, 12.), v(5.21, 0.50, 0.07), TIDE);
		q.block(v(2.58 * s, -0.26, 6.78), v(0.16, 0.56, 6.52), TILE);
		q.block(v(7.55 * s, 1.58, 4.97), v(0.48, 3.16, 8.74), STONE);
		// Two bays, repeated in depth. The low blue-black band marks
		// the high water line even on the walls inside the spring house.
		for z in [3.87, 6.66, 9.59] {
			for a in [2.96, 7.45] {
				let x = a * s;
				q.block(v(x, 1.59, z), v(0.62, 3.18, 0.67), STONE);
				q.block(v(x, 0.36, z), v(0.77, 0.72, 0.8), TIDE);
				q.block(v(x, 1.74, z), v(0.83, 0.22, 0.87), TILE);
				q.block(v(x, 1.89, z), v(0.90, 0.09, 0.93), CHALK);
			}
			q.arc(v(5.2 * s, 1.9, z), v(2.23, 1.39, 0.61), Quat::IDENTITY, 180, 84, CHALK);
		}
		for i in 0..3 {
			let z = 2.18 + 3.2 * i as f32;
			q.beam(v(7.42 * s, 1.24, z), v(5.84 * s, 3.09, z), 0.19, DARK);
		}
		if w.pier(s) {
			pier(q, s * 5.15, w.reach, w.bottom);
		} else {
			rail(q, v(s * 3., 0., 11.88), v(s * 6.28, 0., 11.88));
		}
		rail(q, v(s * 6.52, 0., 11.88), v(s * 10.2, 0., 11.88));
	}
	for (z, mat) in [(3.92, STONE), (6.66, STONE), (9.59, CHALK)] {
		q.arc(v(0., 1.89, z), v(2.95, 1.43, 0.61), Quat::IDENTITY, 180, 83, mat);
	}
	for (y, h, z, c) in
		[(3.04, 0.24, 10.03, DARK), (3.22, 0.13, 10.27, TILE), (3.52, 0.15, 10.37, CHALK)]
	{
		q.block(v(0., y, z), v(15.73, h, 0.26), c);
	}
	// Open grating on the river, a deep seated parapet inland.
	if w.wet {
		for i in 0..9 {
			q.block(v(0., -0.105, 10.1 + 0.22 * i as f32), v(5.22, 0.21, 0.22), PLANK)
		}
		for z in [10.25, 11.72] {
			q.block(v(0., -0.32, z), v(5.35, 0.29, 0.29), DARK)
		}
		rail(q, v(-2.65, 0., 11.83), v(2.65, 0., 11.83));
	} else {
		q.block(v(0., w.bottom * 0.5, 10.98), v(5.2, -w.bottom, 2.04), STONE);
		q.block(v(0., 0.43, 11.87), v(5.6, 0.86, 0.37), TIDE);
		q.block(v(0., 0.91, 11.87), v(5.68, 0.12, 0.45), CHALK);
	}
	// Parapet of the viewing terrace above the arches.
	for i in -3..=3 {
		let x = i as f32 * 2.18;
		q.block(v(x, 4., 10.14), v(2.15, 0.8, 0.31), STONE);
		q.block(v(x, 4.43, 10.14), v(2.19, 0.12, 0.41), TILE);
		q.block(v(x, 4.51, 10.14), v(2.18, 0.04, 0.37), BRONZE);
	}
}

fn pier(q: &mut Quarter, x: f32, end: f32, bottom: f32) {
	let n = ((end - 12.) / 0.26).ceil() as usize;
	let step = (end - 12.) / n as f32;
	for i in 0..n {
		q.block(
			v(x, -0.1, 12. + step * (i as f32 + 0.5)),
			v(2.56, 0.20, step),
			if i % 4 == 0 { WOOD } else { PLANK },
		);
	}
	for s in [-1., 1.] {
		let x = x + s;
		q.block(v(x, -0.29, 6. + end * 0.5), v(0.24, 0.22, end - 11.8), DARK);
		for z in [12.48, end - 0.36] {
			q.cylinder(v(x, bottom * 0.5 + 0.23, z), 0.17, 0.46 - bottom, DARK);
			q.cylinder(v(x, 0.37, z), 0.18, 0.11, BRONZE);
			q.cylinder(v(x, -0.83, z), 0.18, 0.56, TIDE);
		}
	}
}
