//! Palm Court. Deep reveals, slanting shade screens and a civic cleft
//! looking down a narrow tree-lined court. The two inhabited buildings
//! keep their first-floor apartment and design studio.
const LIME: u32 = 0xd4c6ad;
const CHALK: u32 = 0xe2d8bd;
const OCEAN: u32 = 0x376268;
const SHADE: u32 = 0x214353;
const TEAK: u32 = 0x99532e;
const BRASS: u32 = 0xb0884f;
const GUAVA: u32 = 0xa24a30;
const LAGOON: u32 = 0x577778;
const INK: u32 = 0x232b34;
const PAPAYA: u32 = 0xc99558;
const FERN: u32 = 0x24744b;
const STOREY: f32 = 3.8;

use super::*;

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let h = SeededHash::new(seed);
	q.block(vec3(0., -3., 0.), vec3(166., 6., 166.), flagstone(0xa88c71));
	for side in [-1., 1.] {
		let office = side < 0.;
		let hue = if office { OCEAN } else { GUAVA };
		q.section(vec3(side * 22., 0., 1.), 0., |q| {
			screen_house(q, if office { 8 } else { 6 }, hue, true);
			q.section(Vec3::Y * STOREY, 0., |q| suite(q, office));
		});
		for (i, (x, z)) in [
			(22., -27.),
			(26., -58.),
			(24., 31.),
			(22., 62.),
			(56., -56.),
			(56., -23.),
			(57., 8.),
			(56., 38.),
			(54., 66.),
		]
		.into_iter()
		.enumerate()
		{
			let key = i as u32 + if office { 87 } else { 120 };
			let floors = 5 + (h.unit(key) * 8.) as usize;
			let hue = [0x51504b, 0x805341, 0x747663, 0xb48f6e][(h.unit(key + 28) * 3.99) as usize];
			q.section(vec3(side * x, 0., z), side * (h.unit(key + 15) - 0.5) * 0.66, |q| {
				screen_house(q, floors, hue, false)
			});
		}
		// Pools in the pedestrian canyon reflect the folded cloth.
		for i in -2..=6 {
			let z = 9.8 * i as f32;
			let foot = vec3(side * 6.5, 0., z);
			q.batter(foot, vec3(4.2, 0.72, 8.4), 0.9, basalt(0x756350));
			q.batter(foot + Vec3::Y * 0.39, vec3(3.47, 0.12, 7.3), 0.93, glaze(0x214648));
			q.cone(foot + Vec3::Y * 0.49, 1.29, 1.1, 1.04, marble(0xc9b393));
			q.trees.push(foot + Vec3::Y * 1.01);
			q.block(
				foot + vec3(-side * 2.44, 0.04, 0.),
				vec3(0.58, 0.092, 9.81),
				tessera(0x244749),
			);
		}
		for j in 0..4 {
			let z = 6.4 + j as f32 * 0.75;
			let y = 14. + 4. * side + j as f32 * 0.72;
			q.arc_sail(
				vec3(-13., y, z),
				vec3(13., y + side * 2., z + 5.),
				0.72,
				4.32,
				cloth(if j == 0 { BRASS } else { 0xad623a }),
			);
		}
		let y = if office { 56. } else { 68. };
		q.section(vec3(side * 5.7, 0., -46.), -side * 0.18, |q| {
			q.batter(Vec3::Y * (y * 0.5), vec3(9., y, 27.), 0.56, basalt(0x473e38));
			for i in 0..7 {
				let a = vec3(side * (i as f32 - 3.) * 1.34, 0., 12. - i as f32 * 0.53);
				let b = vec3(side * (i as f32 - 1.) * 0.96, y - i as f32 * 3., 7.);
				q.beam(a, b, 0.82, if i % 3 == 0 { brass(0xa57041) } else { marble(0xe1bc90) });
				q.beam(a + Vec3::Z * 0.54, b + Vec3::Z * 0.54, 0.085, glow(0xf2ae59));
			}
		});
	}
	for i in 0..4 {
		q.arc(
			vec3(0., 22. + i as f32 * 4., -37. - i as f32 * 3.),
			vec3(6., 6., 1.6),
			Quat::IDENTITY,
			180,
			68,
			alloy(0x8b6041),
		);
	}
	q.view("skyline", vec3(42., 93., 135.), vec3(0., 23., -9.), 0.91);
	q.view("pool", vec3(-0.9, 3., -2.), vec3(0., 23., -47.), 1.22);
	q.view("city", vec3(36., 45., 68.), vec3(-3., 21., -14.), 1.04);
	q.view("avenue", vec3(1.2, 2.15, 19.), vec3(-1., 15., -24.), 1.24);
	q.view("fins", vec3(-1., 8., -17.), vec3(22., 14., -1.), 1.21);
	for (name, x) in [("office", -22.), ("apartment", 22.)] {
		q.view(name, vec3(x + 3.9, STOREY + 1.58, 5.2), vec3(x - 0.65, STOREY + 1.28, 0.), 1.03);
	}
}

fn screen_house(q: &mut Quarter, floors: usize, hue: u32, occupied: bool) {
	let h = floors as f32 * STOREY;
	let stonework = ashlar(hue);
	let frame = alloy(0x392e28);
	// A covered stair beside the shopfront, open through the first slab.
	if occupied {
		for k in 0..21 {
			let y = STOREY * (k + 1) as f32 / 21.;
			q.block(vec3(-8., y * 0.5, 3. - k as f32 * 0.3), vec3(1.95, y, 0.301), flagstone(LIME));
		}
		for (x, z, dx, dz) in [
			(-10.25, 0., 2.5, 13.8),
			(2.25, 0., 18.5, 13.8),
			(-8., -5.025, 2., 3.75),
			(-8., 5.025, 2., 3.75),
		] {
			q.block(vec3(x, STOREY - 0.15, z), vec3(dx, 0.3, dz), flagstone(LIME));
		}
		q.batter(vec3(1.9, 1.9, -1.), vec3(16., 3.8, 10.), 0.94, stonework);
		q.block(vec3(0., STOREY * 1.5, -6.), vec3(21., STOREY, 0.38), stonework);
	}
	let start = if occupied { STOREY * 2. } else { 0. };
	q.block(
		vec3(0., (h + start) * 0.5 - 0.16, 0.),
		vec3(20., h - start + 0.32, 11.9),
		glaze(0x192b2d),
	);
	for s in [-1., 1.] {
		for i in 0..8 {
			let x = i as f32 * 2.94 - 10.28;
			let reach = h + (i as f32 * 0.72 + s).sin() * 2.2 + 2.4;
			let base = vec3(x, 0., s * 7.3);
			q.batter(base + Vec3::Y * reach * 0.5, vec3(1.46, reach, 3.14), 0.58, stonework);
			let tip = vec3(x + 0.7, reach, s * 7.76);
			q.beam(base + Vec3::Z * s * 1.55, tip, 0.26, brass(0xb08957));
			for j in 2..floors {
				q.block(vec3(x, j as f32 * STOREY, 6.3 * s), vec3(3.01, 0.56, 0.96), stonework);
			}
		}
		// Each wind screen forks from a deep buttress, making a
		// shaded slit with no continuous horizontal balcony band.
		for j in 0..5 {
			let z = j as f32 * 3.12 - 6.24;
			let reach = h + 3. + 5.9 * (j as f32 * 0.82).sin();
			let p = vec3(s * 11.42, 0., z);
			q.batter(p + Vec3::Y * reach * 0.5, vec3(3., reach, 1.4), 0.57, stonework);
			q.beam(p + Vec3::X * s * 1.37, vec3(s * 11.6, reach, z), 0.35, marble(0xe4be89));
			q.blade(
				vec3(s * 11.41, reach, z),
				vec3(0.77, 3., 0.44),
				Quat::from_rotation_z(s * 0.16),
				frame,
			);
			if j < 4 {
				for k in 0..3 {
					let a = p + vec3(0., 3., k as f32 * 0.45 + 0.88);
					q.beam(a, a + vec3(0., h - 3., 0.9), 0.127, brass(0xc18b55));
				}
			}
		}
		for i in 0..floors {
			let y = i as f32 * STOREY;
			q.block(vec3(s * 10.1, y + 0.38, 0.), vec3(0.7, 0.76, 12.3), tessera(0x284649));
		}
	}
	q.batter(Vec3::Y * h, vec3(20.9, 1., 12.8), 0.96, basalt(0x655144));
}

// A 2 m gallery left of the bookcase connects the stair to either suite.
fn suite(q: &mut Quarter, office: bool) {
	let accent = if office { OCEAN } else { GUAVA };
	for k in 0..28 {
		q.block(
			vec3(1.69, 0.012, k as f32 * 0.406 - 5.48),
			vec3(17.23, 0.024, 0.4),
			wood([0xb47446, 0xbc8250, 0xcf915a][k % 3]),
		);
	}
	q.block(vec3(1.12, 1.75, -3.65), vec3(11.9, 3.5, 0.2), if office { OCEAN } else { 0xffdda5 });
	q.block(vec3(1.12, 0.1, -3.52), vec3(11.9, 0.2, 0.09), wood(TEAK));
	q.block(vec3(1.12, 3.32, -3.5), vec3(11.9, 0.24, 0.12), wood(TEAK));
	// A shelving wall with alternating books, art vessels and paper files.
	q.section(vec3(-3.12, 0., -3.23), 0., |q| {
		q.block(vec3(0., 1.63, -0.24), vec3(3.35, 3.26, 0.1), wood(0x5b3323));
		for x in [-1.64, 0., 1.64] {
			q.block(vec3(x, 1.63, 0.), vec3(0.09, 3.26, 0.56), wood(TEAK));
		}
		for k in 0..=5 {
			let y = 0.27 + k as f32 * 0.57;
			q.block(vec3(0., y, 0.), vec3(3.34, 0.075, 0.6), wood(0xd49457));
			if k == 5 {
				continue;
			}
			for side in [-1., 1.] {
				if (k % 2 == 0) == (side < 0.) {
					for j in 0..8 {
						let h = 0.26 + 0.047 * ((j + k) % 4) as f32;
						let x = side * (0.16 + j as f32 * 0.136);
						let tint = [BRASS, GUAVA, LIME, OCEAN, INK][(j + k) % 5];
						q.block(vec3(x, y + 0.04 + h * 0.5, 0.05), vec3(0.128, h, 0.38), tint);
						q.block(vec3(x, y + 0.15, 0.247), vec3(0.094, 0.028, 0.018), LIME);
					}
				} else if office {
					for j in 0..2 {
						q.block(
							vec3(side * 0.79, y + 0.13 + j as f32 * 0.18, 0.),
							vec3(1.05, 0.17, 0.41),
							if j == 0 { LIME } else { 0xbe8753 },
						);
						q.block(
							vec3(side * 0.79, y + 0.13 + j as f32 * 0.18, 0.22),
							vec3(0.25, 0.055, 0.025),
							INK,
						);
					}
				} else {
					for j in 0..2 {
						let p = vec3(side * (0.56 + 0.51 * j as f32), y + 0.04, 0.02);
						let hue = if j == 0 { OCEAN } else { GUAVA };
						q.ball(p + Vec3::Y * 0.16, vec3(0.21, 0.18, 0.21), hue);
						q.cylinder(p + Vec3::Y * 0.33, 0.088, 0.16, hue);
					}
				}
			}
		}
	});
	// Slatted privacy screen, open return beside it.
	for k in 0..12 {
		q.rot(
			vec3(5.45, 1.76, -3.3 + k as f32 * 0.3),
			vec3(0.29, 3.48, 0.1),
			Quat::from_rotation_y(-0.28),
			wood(TEAK),
		);
	}
	for (x, z, s) in [(-4.9, 0.45, 1.1), (3.91, -2.77, 1.18), (5., 3.1, 0.85)] {
		fern(q, vec3(x, 0.03, z), s);
	}
	for x in [-2.8, 0.7, 3.65] {
		let drop = if x == 0.7 { 0.97 } else { 0.69 };
		let y = 3.5 - drop;
		q.cylinder(vec3(x, y + drop * 0.5, -0.6), 0.018, drop, INK);
		q.cone(vec3(x, y, -0.6), 0.38, 0.13, 0.25, if x == 0.7 { accent } else { BRASS });
		q.ball(vec3(x, y - 0.12, -0.6), vec3(0.22, 0.13, 0.22), glow(0xffedb9));
		q.light(vec3(x, y - 0.32, -0.6), 0xffd5a0, 4200., 6.5);
	}
	if office {
		studio(q)
	} else {
		living(q)
	}
}

fn fern(q: &mut Quarter, p: Vec3, s: f32) {
	q.cone(p + Vec3::Y * (0.27 * s), 0.24 * s, 0.36 * s, 0.54 * s, tile(0xe77c43));
	q.cylinder(p + Vec3::Y * (0.55 * s), 0.38 * s, 0.08 * s, LIME);
	let root = p + Vec3::Y * (0.55 * s);
	for i in 0..12 {
		let a = i as f32 * 2.4;
		let tip = root + vec3(a.cos() * 0.62, 0.55 + 0.27 * (i % 5) as f32, a.sin() * 0.62) * s;
		q.beam(root, tip, 0.038 * s, FERN);
		q.rot(
			root.lerp(tip, 0.76),
			vec3(0.145, 0.46, 0.095) * s,
			Quat::from_rotation_arc(Vec3::Y, (tip - root).normalize()),
			[0x398d54, 0x8da831, 0x126746][i % 3],
		);
	}
}

fn low_seat(q: &mut Quarter, x: f32, z: f32, yaw: f32, n: usize, accent: u32) {
	q.section(vec3(x, 0.03, z), yaw, |q| {
		let w = n as f32 + 0.28;
		q.ball(Vec3::Y * 0.18, vec3(w * 0.52, 0.16, 0.65), wood(TEAK));
		q.arc(
			Vec3::Y * 0.54,
			vec3(w * 0.55, 0.81, 0.79),
			Quat::from_rotation_x(-FRAC_PI_2),
			201,
			88,
			wood(0x673024),
		);
		for y in [0.24, 0.85] {
			q.arc(
				Vec3::Y * y,
				vec3(w * 0.555, 0.816, 0.041),
				Quat::from_rotation_x(-FRAC_PI_2),
				200,
				96,
				brass(BRASS),
			);
		}
		for i in 0..n {
			let x = i as f32 - (n - 1) as f32 * 0.5;
			q.ball(vec3(x, 0.357, 0.06), vec3(0.59, 0.175, 0.61), cloth(accent));
			q.ball(vec3(x, 0.64, -0.48 + 0.087 * x * x), vec3(0.53, 0.29, 0.19), cloth(accent));
			if i % 2 == 0 {
				q.rot(
					vec3(x + 0.09, 0.684, -0.17),
					vec3(0.56, 0.56, 0.18),
					Quat::from_rotation_x(-0.22)
						* Quat::from_rotation_z(if i == 0 { 0.15 } else { -0.27 }),
					cloth(if i == 0 { PAPAYA } else { GUAVA }),
				);
			}
		}
	});
}

fn living(q: &mut Quarter) {
	q.block(vec3(0., 0.05, 0.2), vec3(5.6, 0.046, 4.4), cloth(0xc74f32));
	for side in [-1., 1.] {
		for j in 0..=1 {
			q.block(
				vec3(0., 0.079, 0.2 + side * (2.04 - j as f32 * 0.13)),
				vec3(5.34, 0.012, 0.047),
				LIME,
			);
		}
		for k in 0..16 {
			q.rot(
				vec3(-2.4 + k as f32 * 0.32, 0.084, 0.2 + side * 1.74),
				vec3(0.135, 0.015, 0.135),
				Quat::from_rotation_y(PI * 0.25),
				PAPAYA,
			);
		}
	}
	low_seat(q, 0., -1.26, 0., 3, OCEAN);
	low_seat(q, -2.17, 0.72, 1.97, 1, BRASS);
	let center = vec3(0.26, 0.08, 0.43);
	q.cone(center + Vec3::Y * 0.2, 0.49, 0.23, 0.41, wood(TEAK));
	q.cylinder(center + Vec3::Y * 0.425, 0.92, 0.1, wood(0xcf8b51));
	q.block(center + vec3(0.33, 0.51, 0.2), vec3(0.43, 0.065, 0.52), CHALK);
	q.block(center + vec3(0.33, 0.55, 0.2), vec3(0.45, 0.018, 0.54), OCEAN);
	q.cone(center + vec3(-0.32, 0.54, -0.04), 0.15, 0.3, 0.13, LIME);
	for i in 0..6 {
		let a = i as f32 * TAU / 6.;
		q.ball(
			center + vec3(-0.32 + 0.16 * a.cos(), 0.62, -0.04 + 0.16 * a.sin()),
			Vec3::splat(0.094),
			if i % 2 == 0 { GUAVA } else { BRASS },
		);
	}
	// Triptych of overlapping suns and low hills.
	for i in 0..3 {
		let x = -0.54 + i as f32 * 1.27;
		q.block(vec3(x, 2.02, -3.47), vec3(1.19, 1.94, 0.11), wood(TEAK));
		q.block(vec3(x, 2.02, -3.4), vec3(1.07, 1.82, 0.038), LIME);
		q.ball(vec3(x, 2.39, -3.36), vec3(0.39, 0.39, 0.038), [GUAVA, PAPAYA, OCEAN][i]);
		q.ball(vec3(x, 1.61, -3.34), vec3(0.47, 0.46, 0.038), [OCEAN, GUAVA, BRASS][i]);
		q.block(vec3(x, 1.32, -3.30), vec3(1.07, 0.41, 0.049), SHADE);
	}
	// Bed and linen in the screened alcove.
	q.block(vec3(7.7, 0.22, -1.73), vec3(2.3, 0.44, 3.), wood(TEAK));
	q.block(vec3(7.7, 0.56, -1.73), vec3(2.23, 0.26, 2.95), LIME);
	q.block(vec3(7.7, 0.71, -1.28), vec3(2.26, 0.11, 2.08), cloth(OCEAN));
	for x in [7.17, 8.23] {
		q.ball(vec3(x, 0.81, -2.74), vec3(0.52, 0.17, 0.32), CHALK);
	}
	// Open kitchen wall to the right of the entrance.
	for i in 0..5 {
		let p = vec3(7.0 + i as f32 * 0.69, 0., 3.86);
		q.block(p + Vec3::Y * 0.47, vec3(0.66, 0.94, 0.81), wood(TEAK));
		q.block(p + vec3(0., 0.78, -0.45), vec3(0.29, 0.045, 0.07), BRASS);
		q.block(p + Vec3::Y * 2.35, vec3(0.67, 0.9, 0.49), LIME);
	}
	q.block(vec3(8.38, 0.99, 3.86), vec3(3.55, 0.1, 0.91), flagstone(CHALK));
	for x in [9.1, 9.64] {
		q.cylinder(vec3(x, 1.06, 3.86), 0.2, 0.05, INK);
	}
}

fn studio(q: &mut Quarter) {
	// Architect's pin board. The plan and a stepped elevation show two
	// scales of the same project as the model on the work table.
	q.block(vec3(1., 1.96, -3.43), vec3(4.28, 2.31, 0.15), wood(TEAK));
	q.block(vec3(1., 1.96, -3.34), vec3(4.14, 2.17, 0.052), 0x274560);
	for i in -4..=4 {
		q.block(vec3(1., 1.96 + 0.224 * i as f32, -3.307), vec3(3.94, 0.012, 0.014), 0x577e89);
	}
	for i in -8..=8 {
		q.block(vec3(1. + 0.224 * i as f32, 1.96, -3.305), vec3(0.012, 1.97, 0.019), 0x577e89);
	}
	for (x, h, w) in [
		(-0.31, 0.49, 0.67),
		(0.31, 1.18, 0.52),
		(0.31, 1.41, 0.31),
		(0.31, 1.64, 0.14),
		(0.87, 0.82, 0.49),
	] {
		for side in [-1., 1.] {
			q.block(vec3(x + side * w * 0.5, 1.17 + h * 0.5, -3.28), vec3(0.028, h, 0.022), LIME);
		}
		q.block(vec3(x, h + 1.17, -3.28), vec3(w, 0.03, 0.02), LIME);
	}
	q.block(vec3(0.24, 1.17, -3.27), vec3(1.99, 0.032, 0.025), LIME);
	for i in 0..3 {
		for j in 0..3 {
			let tint = if i == 1 && j == 1 { PAPAYA } else { CHALK };
			q.block(
				vec3(1.63 + i as f32 * 0.48, 1.47 + j as f32 * 0.53, -3.28),
				vec3(0.36, 0.39, 0.024),
				tint,
			);
			q.block(
				vec3(1.63 + i as f32 * 0.48, 1.47 + j as f32 * 0.53, -3.26),
				vec3(0.28, 0.3, 0.022),
				SHADE,
			);
		}
	}
	// Two paired stations beside the shared model table.
	for x in [-3.28, 0.92] {
		q.section(vec3(x, 0.025, -1.56), 0., |q| {
			desk(q, 2.62, 1.06);
			for dx in [-0.58, 0.58] {
				let p = vec3(dx, 0.8, -0.18);
				q.block(p + Vec3::Y * 0.2, vec3(0.09, 0.4, 0.11), INK);
				q.block(p + Vec3::Y * 0.05, vec3(0.38, 0.045, 0.32), INK);
				q.block(p + Vec3::Y * 0.53, vec3(0.91, 0.59, 0.14), INK);
				q.block(p + vec3(0., 0.53, 0.08), vec3(0.83, 0.5, 0.025), 0x37526a);
				for i in 0..6 {
					q.block(
						p + vec3(-0.11, 0.37 + i as f32 * 0.06, 0.103),
						vec3(0.31 + 0.047 * (i % 3) as f32, 0.021, 0.014),
						if i % 3 == 0 { PAPAYA } else { LAGOON },
					);
				}
				q.block(p + vec3(0., 0.048, 0.51), vec3(0.64, 0.045, 0.23), INK);
				swivel(q, vec3(dx, 0., 1.), PI);
			}
		});
	}
	// Shaded drafting lamp and a rack of rolled plans.
	q.cylinder(vec3(-2.18, 0.87, -1.36), 0.14, 0.064, INK);
	q.beam(vec3(-2.18, 0.9, -1.36), vec3(-2., 1.49, -1.36), 0.035, BRASS);
	q.beam(vec3(-2., 1.49, -1.36), vec3(-2.36, 1.69, -1.36), 0.036, BRASS);
	q.cone(vec3(-2.36, 1.64, -1.36), 0.16, 0.079, 0.21, PAPAYA);
	q.cone(vec3(-1.12, 0.33, -2.45), 0.23, 0.3, 0.66, INK);
	for k in 0..8 {
		let phi = k as f32 * TAU / 8.;
		let h = 0.99 + 0.13 * (k % 3) as f32;
		q.cylinder(
			vec3(-1.12 + 0.19 * phi.cos(), h * 0.5, -2.45 + 0.19 * phi.sin()),
			0.069,
			h,
			LIME,
		);
	}
	q.section(vec3(-0.34, 0.024, 1.48), 0., |q| {
		desk(q, 3.39, 1.36);
		q.block(vec3(0., 0.845, 0.), vec3(1.93, 0.08, 1.03), OCEAN);
		for (x, z, h) in [
			(-0.68, -0.21, 0.34),
			(-0.42, 0.18, 0.25),
			(-0.08, -0.12, 0.6),
			(0.26, -0.22, 0.36),
			(0.65, 0.14, 0.19),
		] {
			q.block(vec3(x, 0.885 + h * 0.5, z), vec3(0.24, h, 0.29), LIME);
			q.block(vec3(x, 0.945 + h, z), vec3(0.16, 0.12, 0.19), BRASS);
			for i in 1..4 {
				q.block(vec3(x, 0.885 + h * i as f32 * 0.24, z), vec3(0.251, 0.025, 0.31), SHADE);
			}
		}
		for x in [-1.29, 1.31] {
			q.block(vec3(x, 0.82, 0.), vec3(0.42, 0.027, 0.68), LIME);
			q.block(vec3(x, 0.845, 0.), vec3(0.36, 0.027, 0.54), 0x317499);
		}
		swivel(q, vec3(-2.13, 0., 0.), FRAC_PI_2);
		swivel(q, vec3(-0.94, 0., 1.12), PI);
	});
}

fn desk(q: &mut Quarter, w: f32, d: f32) {
	q.batter(vec3(0., 0.76, 0.), vec3(w, 0.11, d), 0.97, wood(0xa96438));
	for side in [-1., 1.] {
		q.arc(
			vec3(side * (w * 0.5 - 0.38), 0., 0.),
			vec3(0.36, 0.73, d * 0.68),
			Quat::IDENTITY,
			180,
			78,
			brass(0x8a6039),
		);
	}
}

fn swivel(q: &mut Quarter, p: Vec3, yaw: f32) {
	q.section(p, yaw, |q| {
		q.cone(Vec3::Y * 0.23, 0.239, 0.061, 0.46, alloy(INK));
		q.cylinder(Vec3::Y * 0.047, 0.32, 0.094, brass(BRASS));
		q.ball(Vec3::Y * 0.48, vec3(0.36, 0.119, 0.34), cloth(0xae5431));
		q.arc(
			Vec3::Y * 0.74,
			vec3(0.409, 0.373, 0.71),
			Quat::from_rotation_x(-FRAC_PI_2),
			164,
			83,
			wood(0x723829),
		);
		q.arc(
			Vec3::Y * 0.82,
			vec3(0.324, 0.291, 0.41),
			Quat::from_rotation_x(-FRAC_PI_2),
			125,
			77,
			cloth(GUAVA),
		);
	});
}
