//! The saffron exchange. Porticoes open onto a through market. At the
//! cross streets the roof breaks for daylight and a view of the cupolas.

use super::*;

const LIME: u32 = 0xffe8b8;
const SUN: u32 = 0xffb737;
const INK: u32 = 0x172336;
const JADE: u32 = 0x097879;
const INDIGO: u32 = 0x22478a;
const MADDER: u32 = 0xb52637;
const DYES: [u32; 6] = [MADDER, INDIGO, SUN, JADE, 0x922957, 0xee6026];
const PLASTERS: [u32; 6] = [LIME, 0xe39e67, 0xf0c790, 0xe5a64f, 0xe38464, 0xf7d5a6];

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let hash = SeededHash::new(seed);
	let marble = stone(0xcfac80);
	ramparts(q, hash);
	q.block(vec3(0., -2., 0.), vec3(46., 4., 78.), marble);
	for s in [-1., 1.] {
		q.block(vec3(32. * s, -2., 0.), vec3(18., 4., 66.), stone(0xba976e));
		q.block(vec3(s * 2.55, 0.016, 0.), vec3(0.26, 0.035, 78.), stone(0x825342));
		for z in [-18., 0., 18.] {
			q.block(vec3(s * 25., 0.012, z), vec3(32., 0.03, 2.8), stone(0xe2c393));
		}
	}
	for i in -19..=19 {
		let z = i as f32 * 2.;
		for s in [-1., 1.] {
			q.rot(
				vec3(s * 2.55, 0.043, z),
				vec3(0.34, 0.025, 0.34),
				Quat::from_rotation_y(PI * 0.25),
				tile(JADE),
			);
		}
	}

	// A pair of stair flights in each bridge house connects roof and street.
	// Outer rows follow a broken building line, leaving shortcuts to both
	// cross streets. Orient their open fronts towards the exchange.
	for (side, s) in [-1., 1.].into_iter().enumerate() {
		for (row, (x, count)) in [(10., 8), (21., 7), (34., 6)].into_iter().enumerate() {
			for i in 0..count {
				let lot = (side * 100 + row * 20 + i) as u32;
				let h = SeededHash::new(seed.wrapping_add(7717 * (lot + 1)));
				let z = (i as f32 - (count - 1) as f32 * 0.5) * 9.;
				// Follow a bend in the trade road. Fix the landings on
				// the two crossings and let each outer lane turn independently.
				let bridge = row == 0 && (i == 1 || i == 7);
				let bend = z * 0.155 + 4. * hash.unit(90 + side as u32);
				let (setback, turn, z) = match row {
					0 if bridge => (0., 0., z),
					0 => (0.19 + h.unit(17) * 0.55, 0.10 * (h.unit(12) - 0.5), z),
					1 => (1.2 + 1.35 * bend.sin(), s * 0.2 * bend.cos(), z + 0.35 * bend.sin()),
					_ => (-0.35 + 2.4 * bend.sin(), s * 0.34 * bend.cos(), z + 2.4 * s),
				};
				if matches!((side, row, i), (0, 1, 1) | (1, 2, 4) | (0, 2, 5)) {
					tower(q, vec3(s * (x + setback), 0., z), 3.18, 16. + h.unit(8) * 4.);
					continue;
				}
				let width = 7.15 + 1.38 * h.unit(11) - turn.abs() * 2.3;
				let high = if row == 0 { 1 } else { (3. * h.unit(5) + 0.37) as usize };
				q.section(vec3((x + setback) * s, 0., z), -s * FRAC_PI_2 + turn, |q| {
					merchant_house(q, h, width, high, row == 0, bridge)
				});
			}
		}
	}
	// The vaulted spine stops short of a sunlit forecourt on each end.
	for i in 0..6 {
		let z = 10. - 5. * i as f32;
		vault(q, z, i);
		for (side, s) in [-1., 1.].into_iter().enumerate() {
			// Leave two diagonal cross passages between the trade rows.
			if i == 2 + side as u32 {
				continue;
			}
			let h = SeededHash::new(seed.wrapping_add(313 * (i + 1) + side as u32));
			q.section(vec3(4.48 * s, 0., z), -s * FRAC_PI_2, |q| {
				booth(q, h, i as usize + side * 2)
			});
		}
	}
	for s in [-1., 1.] {
		for i in 0..3 {
			let h = SeededHash::new(seed.wrapping_add(719 * (i + 1) + (s > 0.) as u32));
			q.section(
				vec3(s * (4.1 + h.unit(3) * 0.54), 0., 16.7 + 5.1 * i as f32),
				-s * FRAC_PI_2 + (h.unit(19) - 0.5) * 0.1,
				|q| booth(q, h, (i + 1) as usize),
			);
		}
	}
	for s in [-1., 1.] {
		gate_pier(q, s);
		let end = vec3(s * 4.78, 1.9, -17.5);
		q.cylinder(end, 0.32, 3.8, stone(LIME));
		q.block(end + Vec3::Y * 1.72, vec3(0.92, 0.5, 0.92), tile(JADE));
	}
	// The guild clocks share one ephemeris, reflected in the fountain.
	let phase = TAU * hash.unit(36);
	armillary(q, vec3(0., 10.22, 12.83), 1.83, phase);
	armillary(q, vec3(0., 3.49, -24.), 0.87, phase);
	// Upper galleries span the alleys. Leave the central sightline open.
	for z in [-22.5, 31.5] {
		crossing(q, z);
	}
	tower(q, vec3(0., 0., -32.5), 4.20, 15. + hash.unit(9) * 2.);
	// The terminal court is an oasis visible along the entire axis.
	q.cylinder(vec3(0., 0.34, -24.), 2.18, 0.68, stone(0xb68a64));
	q.cylinder(vec3(0., 0.69, -24.), 2.29, 0.15, tile(JADE));
	q.cylinder(vec3(0., 0.79, -24.), 2.02, 0.08, 0x4dacc1);
	q.cone(vec3(0., 1.61, -24.), 0.43, 0.14, 1.74, stone(LIME));
	q.cone(vec3(0., 2.26, -24.), 0.14, 1.01, 0.47, tile(JADE));
	q.ball(vec3(0., 2.57, -24.), Vec3::splat(0.24), SUN);
	// Crown the covered market itself. Roof lanterns light the inner stalls.
	for (i, z) in [7.5, -7.5].into_iter().enumerate() {
		let at = vec3(0., 9., z);
		q.cylinder(at, 2.84, 1.8, LIME);
		dome(q, at + Vec3::Y * 0.85, 3.14, if i == 0 { JADE } else { INDIGO });
	}
	for s in [-1., 1.] {
		for z in [-33., -12., 14., 34.] {
			palm(q, vec3(s * 15.3, 0., z), 5.6 + 3.2 * hash.unit((z + 43.) as u32));
		}
	}
	// Dye banners above the open lane. Keep the middle open to frame
	// the armillary from street level.
	for sign in [-1., 1.] {
		let a = vec3(-5.65, 7.84, 19.90 + sign * 5.3);
		let b = vec3(5.65, 7.84, 19.60 + sign * 4.4);
		q.arc_sail(a, b, 1.74, 1.15, cloth(if sign < 0. { JADE } else { MADDER }));
		for lip in [a, b] {
			q.beam(lip, lip + Vec3::X * lip.x.signum() * 2., 0.12, wood(0x553329));
		}
	}
	q.view("town", vec3(35., 39., 76.), vec3(0., 5.2, -1.), 0.80);
	q.view("lane", vec3(1.55, 1.75, 29.), vec3(-0.5, 3.2, 12.), 0.98);
	q.view("bazaar", vec3(-1.5, 1.72, 11.6), vec3(1.3, 2.7, -1.5), 1.08);
}

fn dome(q: &mut Quarter, base: Vec3, r: f32, color: u32) {
	q.cylinder(base, r * 1.05, 0.22, tile(SUN));
	q.cylinder(base + Vec3::Y * r * 0.08, r, r * 0.16, tile(color));
	for k in 0..8 {
		let a = k as f32 * PI / 16.;
		let b = a + PI / 16.;
		q.cone(
			base + Vec3::Y * r * (0.16 + 0.56 * (a.sin() + b.sin())),
			r * a.cos(),
			(r * b.cos()).max(0.025),
			r * 1.12 * (b.sin() - a.sin()),
			tile(color),
		);
	}
	for j in 0..8 {
		q.section(base, j as f32 * TAU / 8., |q| {
			for k in 0..4 {
				let point = |i: i32| {
					let t = i as f32 * PI / 8.;
					vec3(0., r * (0.16 + 1.12 * t.sin()), r * t.cos() * 1.03)
				};
				q.beam(point(k), point(k + 1), 0.07, tile(0x64bba4));
			}
		});
	}
	let top = base + Vec3::Y * r * 1.25;
	q.cone(top + Vec3::Y * 0.48, 0.36, 0.04, 1.24, SUN);
	q.ball(top + Vec3::Y * 1.06, Vec3::splat(0.17), SUN);
}

/// Celestial navigation instruments. The nine orbit markers once
/// indicated the exchange rates on the nine caravan routes.
fn armillary(q: &mut Quarter, p: Vec3, r: f32, phase: f32) {
	let orbit = Quat::from_rotation_z(0.44) * Quat::from_rotation_x(1.22);
	q.torus(p, r, r * 0.057, Quat::from_rotation_x(FRAC_PI_2), tile(SUN));
	q.torus(p, r * 0.9, r * 0.029, orbit, glow(0x82f4db));
	q.torus(p, r * 0.72, r * 0.049, Quat::from_rotation_z(-0.63), tile(SUN));
	q.rock(p, vec3(0.24, 0.50, 0.24) * r, Quat::from_rotation_z(0.32), glow(0xffba61));
	for j in 0..9 {
		let t = phase + TAU * j as f32 / 9.;
		let planet = p + orbit * vec3(t.cos(), 0., t.sin()) * r * 0.9;
		q.ball(
			planet,
			Vec3::splat(r * if j == 0 { 0.16 } else { 0.077 }),
			tile(if j == 0 { INDIGO } else { SUN }),
		);
	}
}

fn tower(q: &mut Quarter, center: Vec3, r: f32, h: f32) {
	q.section(center, 0., |q| {
		q.cone(Vec3::Y * (h - 6.) * 0.5, r * 1.24, r * 0.79, h - 6., 0xe69f60);
		q.cylinder(Vec3::Y * (h - 3.), r * 0.83, 6., 0xf3bf74);
		for y in [h - 6., h - 0.4, h + 2.6] {
			q.cone(Vec3::Y * (y - 0.3), r * 0.79, r * 1.09, 0.7, tile(JADE));
			q.torus(Vec3::Y * y, r * 1.08, 0.13, Quat::IDENTITY, tile(SUN));
			q.cylinder(Vec3::Y * (y + 0.16), r * 1.08, 0.30, LIME);
		}
		for i in 0..12 {
			q.section(Vec3::ZERO, i as f32 * TAU / 12., |q| {
				q.block(vec3(0., h - 3.3, r * 0.83), vec3(0.62, 3.4, 0.14), INK);
				q.ball(vec3(0., h - 1.65, r * 0.83), vec3(0.31, 0.46, 0.12), INK);
				q.cylinder(vec3(0., h + 1.18, r * 0.84), 0.16, 2.5, LIME);
				q.beam(vec3(0., 0.1, r * 1.24), vec3(0., h - 6.2, r * 0.79), 0.25, stone(0xf0bf84));
			});
		}
		dome(q, Vec3::Y * (h + 3.), r, JADE);
		if r > 4. {
			armillary(q, Vec3::Y * (h + 3. + 2.34 * r), r * 0.86, h);
		} else {
			q.torus(Vec3::Y * (h + 4.), r * 1.27, 0.081, Quat::from_rotation_z(0.36), tile(SUN));
		}
	});
}

fn merchant_house(
	q: &mut Quarter,
	h: SeededHash,
	width: f32,
	high: usize,
	inner: bool,
	bridge: bool,
) {
	let plaster = PLASTERS[(h.unit(3) * 5.99) as usize];
	let dye = DYES[(h.unit(13) * 5.99) as usize];
	let rim = width * 0.5;
	let oak = wood(0x593130);
	let top = (high + 1) as f32 * 3.95;
	// A genuinely open lower shop, flanked by a narrow service passage.
	// Deep shutters and contrasting whitewash carry around the rear
	// elevation, where the cross streets meet the loading entrances.
	q.block(vec3(0., top * 0.5, -3.70), vec3(width, top, 0.38), plaster);
	for j in 0..=high {
		let y = j as f32 * 3.95;
		q.block(vec3(0., y + 3.80, -3.97), vec3(width, 0.23, 0.42), oak);
		for x in [-rim * 0.58, 0., rim * 0.58] {
			q.block(vec3(x, y + 1.9, -3.91), vec3(1.23, 1.87, 0.14), wood(dye));
			q.block(vec3(x, y + 1.9, -4.), vec3(0.12, 1.87, 0.08), oak);
			q.block(vec3(x, y + 2.91, -4.03), vec3(1.59, 0.14, 0.54), LIME);
		}
	}
	for s in [-1., 1.] {
		q.block(vec3(s * (rim - 0.15), top * 0.5, 0.), vec3(0.3, top, 7.4), plaster);
		q.block(vec3(s * (rim - 0.70), 1.93, 3.60), vec3(1.3, 3.86, 0.48), plaster);
		q.cylinder(vec3(s * (rim - 1.55), 1.97, 3.82), 0.22, 3.94, stone(0xf5d7a9));
		q.block(vec3(s * (rim - 1.55), 3.55, 3.82), vec3(0.68, 0.34, 0.68), oak);
	}
	for j in 1..=high + 1 {
		let y = j as f32 * 3.95;
		if inner && (j <= high || bridge) {
			let s = if j % 2 == 1 { -1. } else { 1. };
			let stair_x = s * (rim - 1.0);
			// Alternate directions between floors so both ends meet landings.
			q.block(vec3(-s * 0.94, y - 0.12, 0.22), vec3(width - 1.88, 0.24, 8.1), oak);
			q.block(vec3(s * (rim - 0.94), y - 0.12, 0.22 + s * 3.40), vec3(1.88, 0.24, 1.30), oak);
			q.block(vec3(s * (rim - 0.94), y - 0.12, 0.22 - s * 3.40), vec3(1.88, 0.24, 1.30), oak);
			for k in 0..21 {
				let u = (k as f32 + 0.5) / 21.;
				q.block(
					vec3(stair_x, y - 3.95 + u * 3.95, 0.22 + s * 5.5 * (u - 0.5)),
					vec3(1.43, 0.22, 0.275),
					oak,
				);
			}
		} else {
			q.block(vec3(0., y - 0.12, 0.22), vec3(width + 0.15, 0.24, 8.10), oak);
		}
		if j > high {
			break;
		}
		let bay = width / 3.;
		for k in -1..=1 {
			let x = k as f32 * bay;
			// Sills and heads span the whole bay, leaving a real opening.
			q.block(vec3(x, y + 0.55, 3.60), vec3(bay, 1.10, 0.46), plaster);
			q.block(vec3(x, y + 3.22, 3.60), vec3(bay, 1.02, 0.46), plaster);
			for s in [-1., 1.] {
				q.block(
					vec3(x + s * (bay * 0.25 + 0.30), y + 1.9, 3.60),
					vec3(bay * 0.5 - 0.60, 1.62, 0.46),
					plaster,
				);
				q.block(vec3(x + s * 0.91, y + 1.9, 3.91), vec3(0.54, 1.63, 0.12), wood(dye));
			}
			q.block(vec3(x, y + 1.04, 3.91), vec3(1.86, 0.14, 0.48), LIME);
			q.block(vec3(x, y + 1.90, 3.66), vec3(0.08, 1.67, 0.12), oak);
		}
		if j == 1 || h.unit(83) > 0.56 {
			q.block(vec3(0., y, 4.29), vec3(width - 0.24, 0.22, 1.35), oak);
			q.block(vec3(0., y + 0.85, 4.89), vec3(width - 0.24, 0.13, 0.12), oak);
			for i in -4..=4 {
				q.block(
					vec3(i as f32 * (width - 0.37) / 8., y + 0.44, 4.89),
					vec3(0.09, 0.88, 0.10),
					oak,
				);
			}
			q.block(vec3(0., y + 0.39, 4.98), vec3(1.82, 1.08, 0.045), cloth(dye));
		}
	}
	for s in [-1., 1.] {
		q.block(vec3(s * (rim - 0.16), top + 0.31, 0.), vec3(0.32, 0.64, 7.8), plaster);
		if bridge {
			q.block(
				vec3(s * (rim + 1.10) * 0.5, top + 0.31, 3.8),
				vec3(rim - 1.10, 0.64, 0.32),
				plaster,
			);
		}
	}
	if !bridge {
		q.block(vec3(0., top + 0.31, 3.8), vec3(width, 0.64, 0.32), plaster);
	}
	if inner {
		// A back counter faces the open lower store. At home the
		// low divan and tea table stay between the stair flights.
		q.block(vec3(0., 0.45, -2.23), vec3(2.75, 0.9, 0.68), oak);
		q.block(vec3(0., 0.95, -2.23), vec3(2.84, 0.10, 0.82), LIME);
		for k in 0..3 {
			let x = (k as f32 - 1.) * 0.79;
			q.cone(vec3(x, 1.30, -2.20), 0.28, 0.32, 0.60, tile(dye));
			q.cylinder(vec3(x, 1.62, -2.20), 0.34, 0.08, tile(SUN));
		}
		q.block(vec3(0., 3.98, -0.14), vec3(2.99, 0.05, 3.77), cloth(dye));
		q.block(vec3(0., 4.22, -1.63), vec3(2.4, 0.45, 0.80), wood(0x6f402c));
		for i in -1..=1 {
			q.ball(vec3(0.73 * i as f32, 4.52, -1.68), vec3(0.40, 0.18, 0.37), cloth(dye));
		}
		q.cylinder(vec3(0., 4.22, -0.26), 0.29, 0.48, oak);
		q.cylinder(vec3(0., 4.50, -0.26), 0.62, 0.12, wood(0xd18241));
		q.ball(vec3(0., 4.72, -0.26), vec3(0.21, 0.18, 0.17), tile(JADE));
	}
	// Sun-baked buttresses and eroded stone along the corners.
	for side in [-1., 1.] {
		// Side elevations carry the dye-house mark in circular tiles.
		let roundel = vec3(side * (rim + 0.01), top - 1.77, 0.);
		let plane = Quat::from_rotation_z(FRAC_PI_2);
		q.ball(roundel, vec3(0.14, 1.06, 1.06), tile(dye));
		q.torus(roundel, 1.05, 0.13, plane, stone(LIME));
		q.torus(roundel + Vec3::X * side * 0.12, 0.65, 0.08, plane, tile(SUN));
		q.ball(roundel + Vec3::X * side * 0.13, vec3(0.19, 0.36, 0.36), tile(JADE));
		for j in 0..4 {
			let a = h.unit(91 + j);
			let z = (j as f32 - 1.5) * 1.72;
			q.rock(
				vec3(side * (rim - 0.16), top + 0.46, z),
				vec3(0.22, 0.21 + 0.35 * a, 1.26),
				Quat::from_rotation_x(0.42 * (a - 0.5)),
				plaster,
			);
		}
		for depth in [-3.45, 3.45] {
			let foot = vec3(side * (rim - 0.33), 0., depth);
			q.cone(foot + Vec3::Y * top * 0.5, 0.55, 0.31, top, plaster);
			q.rock(
				foot + Vec3::Y * 0.49,
				vec3(0.69, 1.13, 0.68),
				Quat::from_rotation_x(side * 0.13),
				stone(0xba855a),
			);
			q.rock(
				foot + Vec3::Y * (top + 0.38),
				vec3(0.4, 0.54, 0.55),
				Quat::from_rotation_z(0.23),
				plaster,
			);
		}
	}
	if bridge {
		return;
	}
	// Rooftop dyers dry silk in the wind between leaning cedar masts.
	if h.unit(47) > 0.35 {
		let a = vec3(-rim + 0.61, top + 1.21 + h.unit(39) * 1.3, -0.61);
		let b = vec3(rim - 0.63, top + 2.1 + h.unit(40) * 2.2, 0.77);
		let width = 2.9 + h.unit(78) * 1.75;
		let cross = vec3(b.z - a.z, 0., a.x - b.x).normalize() * width * 0.5;
		for peak in [a, b] {
			q.beam(vec3(peak.x * 0.76, top - 0.08, peak.z), peak, 0.15, oak);
			q.beam(peak - cross, peak + cross, 0.12, oak);
			q.ball(peak, Vec3::splat(0.2), tile(SUN));
		}
		q.arc_sail(a, b, width, 0.96 + h.unit(50) * 0.51, cloth(dye));
	} else if !inner {
		let r = 1.8 + h.unit(76) * 0.98;
		let base = vec3(0., top, -0.65);
		q.cone(base + Vec3::Y * 0.64, r * 1.14, r, 1.28, plaster);
		dome(q, base + Vec3::Y * 1.28, r, dye);
	}
}

// Segment lengths use the chord of the arc. Each alternate course is
// slightly proud of its neighbour to pick up light from the arcade.
fn vault(q: &mut Quarter, z: f32, bay: u32) {
	let r = 4.78;
	let spring = 3.78;
	let da = PI / 18.;
	let front = z + 2.50;
	let fascia = if bay == 0 { tile(JADE) } else { stone(0xecc882) };
	for j in 0..18 {
		let angle = (j as f32 + 0.5) * da;
		let radial = vec3(angle.cos(), angle.sin(), 0.);
		let at = |depth, radius| vec3(0., spring, depth) + radial * radius;
		let tilt = Quat::from_rotation_z(angle - FRAC_PI_2);
		let chord = 2. * r * (da * 0.5).tan();
		let sky = (8..=9).contains(&j) && bay % 3 == 2;
		if !sky {
			q.rot(
				at(z, r),
				vec3(chord + 0.045, 0.24, 4.99),
				tilt,
				if (j + bay as i32) % 3 == 1 { 0xf5cf94 } else { 0xffdfa7 },
			);
		}
		let color = if j % 2 == 0 { LIME } else { fascia };
		q.rot(at(front, r - 0.06), vec3(chord, 0.67, 0.48), tilt, color);
		q.rot(at(front, r - 0.41), vec3(chord * 0.93, 0.10, 0.56), tilt, tile(INDIGO));
		if bay == 0 {
			q.rot(
				at(front + 0.25, r + 0.20),
				vec3(0.30, 0.30, 0.08),
				tilt * Quat::from_rotation_z(PI / 4.),
				SUN,
			);
		}
	}
	for s in [-1., 1.] {
		let col = vec3(s * r, 0., front);
		q.cylinder(col + Vec3::Y * 1.9, 0.29, 3.8, stone(0xe9ca93));
		for y in [0.3, spring - 0.27] {
			q.block(col + Vec3::Y * y, vec3(0.76, 0.52, 0.80), tile(JADE));
			q.block(col + Vec3::Y * (y + 0.24), vec3(0.86, 0.12, 0.88), SUN);
		}
		q.block(vec3(s * r, 3.76, z), vec3(0.40, 0.35, 4.98), wood(0x633121));
		// Stained glass pendants sit clear of heads and cart loads.
		let at = vec3(s * 2.38, 4.25 + bay as f32 * 0.065, z);
		q.beam(at, vec3(at.x, 7.87, z), 0.038, wood(INK));
		q.cone(at + Vec3::Y * 0.40, 0.37, 0.12, 0.32, tile(SUN));
		q.ball(at, vec3(0.27, 0.41, 0.27), glow(0xff9e35));
		q.torus(at, 0.49, 0.036, Quat::from_rotation_z(0.64 * s), tile(SUN));
		q.torus(at, 0.50, 0.019, Quat::from_rotation_x(1.17), tile(JADE));
		q.cone(at - Vec3::Y * 0.39, 0.06, 0.30, 0.24, tile(SUN));
	}
	q.light(vec3(0., 3.8, z), 0xffc47f, 2550., 8.);
}

fn booth(q: &mut Quarter, h: SeededHash, index: usize) {
	let cedar = wood(0x82482b);
	let stain = wood(0x52283a);
	let dye = DYES[(index + (h.unit(22) * 4.) as usize) % DYES.len()];
	let trim = cloth(dye);
	// Dyed silk bows under the awning rail. All bulk goods face
	// the aisle, leaving an open strip behind the counter for the owner.
	for s in [-1., 1.] {
		for z in [-1.20, 1.17] {
			q.block(vec3(s * 1.89, 1.43, z), vec3(0.12, 2.86, 0.12), cedar);
		}
		q.beam(vec3(s * 1.89, 3.26, -1.32), vec3(s * 1.89, 2.76, 1.67), 0.12, stain);
	}
	q.block(vec3(0., 1.54, -1.20), vec3(3.83, 3.05, 0.12), stain);
	q.block(vec3(0., 1.76, -1.11), vec3(2.35, 2.28, 0.06), trim);
	q.block(vec3(0., 2.76, 1.45), vec3(4.05, 0.12, 0.12), cedar);
	for i in 0..7 {
		let x = (i as f32 - 3.) * 0.586;
		let fabric = if i % 2 == 1 { trim } else { LIME };
		q.arc_sail(vec3(x, 3.26, -1.32), vec3(x, 2.74, 1.72), 0.588, 0.15, fabric);
		q.block(vec3(x, 2.65, 1.72), vec3(0.58, 0.19, 0.034), fabric);
		q.ball(vec3(x, 2.56, 1.72), vec3(0.29, 0.18, 0.03), fabric);
		q.ball(vec3(x, 2.33, 1.72), vec3(0.056, 0.10, 0.056), SUN);
	}
	q.block(vec3(0., 0.49, 1.), vec3(3.55, 0.92, 0.81), cedar);
	q.block(vec3(0., 0.91, 1.), vec3(3.86, 0.12, 0.98), stain);
	q.block(vec3(0., 0.62, 1.49), vec3(2.95, 0.72, 0.048), trim);
	q.block(vec3(0., 0.28, 1.52), vec3(2.96, 0.07, 0.045), SUN);
	for j in 0..2 {
		let shelf = 0.96 + j as f32 * 0.68;
		q.block(vec3(0., shelf, -0.80), vec3(3.54, 0.13, 0.62), cedar);
		for k in 0..5 {
			let a = h.unit(100 + j * 7 + k);
			let c = DYES[(k as usize + index) % DYES.len()];
			let p = vec3((k as f32 - 2.) * 0.65, shelf + 0.07, -0.81);
			q.cylinder(p + Vec3::Y * 0.17, 0.19, 0.34, tile(c));
			q.cone(p + Vec3::Y * (0.42 + a * 0.04), 0.19, 0.09, 0.16 + a * 0.08, LIME);
		}
	}
	match index % 3 {
		0 => {
			// Cinnabar, indigo, yellow ochre and two sacks of spices.
			for (i, c) in [0xc3210d, 0xfbaa16, 0x831839, 0x658c3d, 0xfe6a07].into_iter().enumerate()
			{
				let p = vec3((i as f32 - 2.) * 0.71, 0.97, 1.);
				let height = 0.22 + 0.23 * h.unit(211 + i as u32);
				q.cone(p + Vec3::Y * 0.09, 0.22, 0.34, 0.18, wood(0xbb7139));
				q.cone(p + Vec3::Y * (0.18 + height * 0.5), 0.31, 0.034, height, c);
			}
		}
		1 => {
			for i in 0..6 {
				let x = (i as f32 - 2.5) * 0.57;
				let height = 0.22 + h.unit(i + 23) * 0.26;
				let p = vec3(x, 0.97 + height, 1.);
				q.ball(p, vec3(0.22, height, 0.22), tile(DYES[i as usize]));
				q.cylinder(p + Vec3::Y * height, 0.093, 0.23, LIME);
				q.cylinder(p + Vec3::Y * (height + 0.12), 0.129, 0.06, tile(SUN));
			}
		}
		_ => {
			for i in 0..4 {
				let x = (i as f32 - 1.5) * 0.90;
				for k in 0..(2 + (h.unit(87 + i) * 3.) as usize) {
					q.block(
						vec3(x, 1.03 + k as f32 * 0.12, 1.),
						vec3(0.82, 0.12, 0.75),
						cloth(DYES[(k + i as usize) % 6]),
					);
				}
			}
		}
	}
}

fn crossing(q: &mut Quarter, z: f32) {
	let oak = wood(0x653821);
	let base = vec3(0., 7.83, z);
	q.block(base, vec3(12.60, 0.34, 2.1), oak);
	for s in [-1., 1.] {
		let lip = base + Vec3::Z * s;
		q.block(lip + Vec3::Y * 0.68, vec3(12.4, 1.1, 0.14), 0xdc995a);
		q.block(lip + Vec3::Y * 1.23, vec3(12.46, 0.12, 0.26), tile(JADE));
		for i in -7..=7 {
			q.rot(
				lip + vec3(i as f32 * 0.77, 0.71, s * 0.08),
				vec3(0.37, 0.37, 0.09),
				Quat::from_rotation_z(PI / 4.),
				tile(if i % 2 == 0 { INDIGO } else { LIME }),
			);
		}
		for end in [-1., 1.] {
			q.beam(lip + vec3(end * 6.20, -2.2, 0.), lip + vec3(end * 3., 0., 0.), 0.23, oak);
		}
	}
	for (i, x) in [-4., -2., 0., 2., 4.].into_iter().enumerate() {
		q.block(base + vec3(x, 0., 1.16), vec3(1.25, 3. + (i % 2) as f32, 0.04), cloth(DYES[i]));
	}
}

fn palm(q: &mut Quarter, at: Vec3, h: f32) {
	q.cone(at + Vec3::Y * 0.4, 0.58, 0.80, 0.80, tile(0x993e28));
	q.cone(at + Vec3::Y * h * 0.5, 0.26, 0.13, h, wood(0x9a6040));
	for i in 0..15 {
		let incline = 0.53 + (i % 5) as f32 * 0.26;
		let leaf = if i % 2 == 0 { 0x59772e } else { 0x84983b };
		let tilt = Quat::from_rotation_y(i as f32 * 2.4) * Quat::from_rotation_z(-incline);
		q.blade(at + Vec3::Y * h + tilt * Vec3::Y * 0.98, vec3(0.78, 0.98, 0.28), tilt, leaf);
	}
}

// Two stepped jambs mark the western and eastern guilds. The glazed
// thread of the vault runs down the piers to meet the street mosaic.
fn gate_pier(q: &mut Quarter, side: f32) {
	let p = vec3(5.10 * side, 0., 12.98);
	let dye = if side < 0. { MADDER } else { INDIGO };
	q.block(p + Vec3::Y * 3.91, vec3(1.52, 7.82, 1.03), stone(0xe2ad73));
	for y in [0.54, 3.66, 7.53] {
		q.block(p + Vec3::Y * y, vec3(1.72, 0.36, 1.32), tile(JADE));
		q.block(p + Vec3::Y * (y + 0.24), vec3(1.82, 0.12, 1.37), LIME);
	}
	for s in [-1., 1.] {
		q.cylinder(p + vec3(s * 0.56, 2., 0.52), 0.12, 3.38, LIME);
	}
	q.block(p + vec3(0., 5.92, 0.58), vec3(1.04, 2.83, 0.09), cloth(dye));
	q.rot(p + vec3(0., 5.91, 0.66), vec3(0.64, 0.64, 0.10), Quat::from_rotation_z(PI * 0.25), SUN);
	q.block(p + vec3(0., 5.91, 0.75), vec3(0.31, 0.31, 0.10), tile(JADE));
	q.cone(p + Vec3::Y * 8.20, 0.85, 0.18, 0.86, tile(JADE));
	q.ball(p + Vec3::Y * 8.78, Vec3::splat(0.23), SUN);
	let lamp = p + vec3(0., 2.61, 1.06);
	q.beam(lamp + Vec3::Y * 0.49, p + vec3(0., 3.45, 0.46), 0.10, wood(0x663624));
	q.cylinder(lamp, 0.21, 0.62, glow(0xffbc46));
	q.cone(lamp + Vec3::Y * 0.40, 0.31, 0.09, 0.25, tile(SUN));
	q.light(lamp, 0xffc981, 1100., 4.);
}

/// The raised causeway enters between watch drums. A second, narrower
/// gate opens east and west to the orchards along the outer trade road.
fn ramparts(q: &mut Quarter, h: SeededHash) {
	let sandstone = stone(0xc78d58);
	let limestone = stone(0xf2cc91);
	for side in [-1., 1.] {
		for end in [-1., 1.] {
			let drum = vec3(side * 5.82, 0., end * 39.);
			let shoulder = vec3(side * 22., 0., end * 39.);
			let elbow = vec3(side * 42., 0., end * 32.);
			let wicket = vec3(side * 42., 0., end * 2.8);
			for step in 0..4 {
				let z = 5.8 - step as f32 * 1.5;
				q.block(
					vec3(side * (25. + 4. * step as f32), -2., end * (33. + 0.5 * z)),
					vec3(4., 4., z),
					sandstone,
				);
			}
			for (a, b) in [(drum, shoulder), (shoulder, elbow), (elbow, wicket)] {
				let d = b - a;
				let length = d.length();
				let count = (length / 1.63).ceil() as usize;
				q.section(a.midpoint(b), d.x.atan2(d.z), |q| {
					q.block(Vec3::Y * 0.12, vec3(2.1, 8.24, length), sandstone);
					q.block(Vec3::Y * 4.23, vec3(2.36, 0.32, length), limestone);
					q.block(Vec3::Y * 3.76, vec3(2.16, 0.19, length), tile(JADE));
					for i in 0..count {
						let z = length * ((i as f32 + 0.5) / count as f32 - 0.5);
						q.block(vec3(0., 4.82, z), vec3(1.94, 0.9, 0.86), sandstone);
					}
				});
			}
			for (p, r, y) in
				[(drum, 2.68, 8.6), (shoulder, 1.8, 5.7), (elbow, 2.47, 6.4), (wicket, 1.31, 5.8)]
			{
				q.cone(p + Vec3::Y * (y - 4.) * 0.5, r * 1.19, r * 0.91, y + 4., sandstone);
				q.cone(p + Vec3::Y * (y - 0.60), r * 0.89, r * 1.13, 0.87, limestone);
				q.cylinder(p + Vec3::Y * (y - 0.1), r * 1.13, 0.35, tile(JADE));
				for j in 0..10 {
					q.section(p, TAU * j as f32 / 10., |q| {
						q.block(
							vec3(0., y + 0.42, r * 0.93),
							vec3(0.29 * r, 0.82, 0.48),
							limestone,
						);
						q.block(vec3(0., y - 1.95, r * 0.98), vec3(0.18, 1.22, 0.16), INK);
					});
				}
			}
			q.cone(drum + Vec3::Y * 9.32, 1.91, 0.1, 2.66, tile(INDIGO));
			q.ball(drum + Vec3::Y * 10.77, Vec3::splat(0.24), SUN);
			// A planted berm follows the glacis, with clusters of
			// columnar cypress marking the turns in the wall.
			for j in 0..18 {
				let t = (j as f32 + 0.5) / 18.;
				let a = h.unit(520 + j);
				let p = if t < 0.55 {
					vec3(side * (9. + t * 63.), 0., end * (41.2 - ((t - 0.22) * 21.).max(0.)))
				} else {
					vec3(side * 44., 0., end * (4. + (1. - t) * 65.))
				};
				q.rock(
					p - Vec3::Y * 1.65,
					vec3(3.9, 2.62, 3.8),
					Quat::from_rotation_y(4. * a),
					stone(0xb4885c),
				);
				q.rock(
					p + Vec3::Y * 0.64,
					vec3(2.61, 0.9 + a, 2.26),
					Quat::from_rotation_y(a),
					if j % 3 == 0 { 0x7a973f } else { 0x476c40 },
				);
				if j % 4 < 2 {
					let y = 2.3 + 2.2 * a;
					q.cylinder(p + Vec3::Y, 0.23, 2.52, wood(0x734431));
					q.rock(
						p + Vec3::Y * (y + 1.35),
						vec3(1.1, y, 1.18),
						Quat::from_rotation_z(0.15 * a),
						0x265939,
					);
				}
			}
		}
		q.block(vec3(43. * side, -2., 0.), vec3(4., 4., 3.5), sandstone);
		let gate = vec3(0., 0., 39. * side);
		q.block(gate + Vec3::Y * 6.7, vec3(9., 0.71, 2.18), limestone);
		q.block(gate + Vec3::Y * 7.21, vec3(9., 0.48, 2.13), tile(JADE));
		q.block(gate + Vec3::Y * 7.54, vec3(9., 0.18, 2.29), SUN);
		q.block(gate + vec3(0., -0.32, 4. * side), vec3(6.4, 0.64, 8.), sandstone);
		for hand in [-1., 1.] {
			let rail = gate + vec3(3. * hand, 0., 4. * side);
			q.block(rail + Vec3::Y * 0.53, vec3(0.30, 1.06, 8.), limestone);
			q.block(rail + Vec3::Y * 1.09, vec3(0.36, 0.11, 8.05), tile(JADE));
			for end in [-1., 1.] {
				q.cone(rail + vec3(0., -1.42, end * 3.44), 0.75, 0.48, 5.16, sandstone);
			}
		}
		for i in 0..12 {
			let f = i as f32;
			q.block(
				gate + vec3(0., -2.11 - 0.088 * f, side * (8.2 + 0.4 * f)),
				vec3(6.4, 3.82 - 0.176 * f, 0.4),
				limestone,
			);
		}
	}
}
