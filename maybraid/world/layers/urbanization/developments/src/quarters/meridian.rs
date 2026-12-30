//! Two descendants of a ring observatory. Meridian is a working shipyard.
//! At Eclipse the berths have become gardens around a suspended relic.
use super::*;
use bevy_math::vec3 as v;

const BONE: u32 = 0xffe5b9;
const BRASS: u32 = 0xe19739;
const BRONZE: u32 = 0x985222;
const INK: u32 = 0x162637;
const MINT: u32 = 0x59fff3;
const DAWN: u32 = 0xff982b;
const RED: u32 = 0xbe4127;
const JADE: u32 = 0x126972;

pub(super) fn build(q: &mut Quarter, seed: u32, eclipse: bool) {
	let h = SeededHash::new(seed);
	let light = if eclipse { DAWN } else { MINT };
	let core = v(0., 2., -5.);
	let radius = if eclipse { 16. } else { 21. };
	platform(q, core, radius, light);
	q.section(core, 0., |q| {
		for i in 0..36 {
			let a = TAU * i as f32 / 36.;
			q.section(Vec3::ZERO, a, |q| {
				q.block(
					v(0., 0.055, radius - 4.),
					v(0.17, 0.08, if i % 3 == 0 { 4.5 } else { 2. }),
					BRASS,
				);
				if i % 3 == 0 {
					q.ball(v(0., 0.11, radius - 6.6), v(0.25, 0.08, 0.25), glow(light));
				}
			});
		}
		if eclipse {
			relic(q);
		} else {
			transit_gate(q);
		}
	});
	// The causeway continues to land. Side spans meet the rims of both decks.
	bridge(q, core + Vec3::Z * (radius - 1.), v(0., 2., 53.), 7., light);
	platform(q, v(0., 2., 57.), 8., light);
	q.section(v(0., 2., 50.), 0., |q| arch(q, 4.9, light));
	for i in 0..30 {
		let y = 2. - i as f32 * 0.18;
		q.block(v(0., y - 0.17, 64. + i as f32 * 0.35), v(6., 0.34, 0.39), stone(0xb99970));
	}
	let count = if eclipse { 7 } else { 5 };
	for i in 0..count {
		let a = TAU * (i + 1) as f32 / (count + 1) as f32 + (h.unit(i) - 0.5) * 0.11;
		let dir = v(a.sin(), 0., a.cos());
		let d = 40. + 5. * h.unit(i + 15);
		let r = if eclipse { 9. + h.unit(i + 70) * 2.8 } else { 13.5 };
		let dock = core + dir * d;
		platform(q, dock, r, light);
		bridge(q, core + dir * (radius - 0.7), dock - dir * (r - 0.75), 4.1, light);
		q.section(dock, a, |q| {
			if eclipse || i == 1 || i == 3 {
				chapel(q, h.unit(401 + i), light, if eclipse { JADE } else { BONE });
			} else {
				berth(q, light);
				q.section(v(0., 1.47, 0.), 0.52 + h.unit(i + 77), |q| {
					ship(q, if i == 0 { RED } else { BONE })
				});
			}
			for side in [-1., 1.] {
				q.section(v(side * (r - 2.5), 0., 0.), a * 1.6, |q| {
					tree(q, h.unit(i + 75), eclipse)
				});
			}
		});
	}
	if eclipse {
		q.view("eclipse", v(-32., 34., 69.), v(0., 14., -6.), 0.88);
		q.view("relic", v(3.6, 4.1, 17.5), v(-1., 12., -5.), 1.14);
	} else {
		q.section(v(-14., 15., 13.), -0.45, |q| ship(q, RED));
		q.view("port", v(35., 37., 74.), v(0., 13., -6.), 0.87);
		q.view("span", v(-1.8, 4., 43.), v(0., 14., -8.), 0.94);
		q.view("flight", v(-25., 19., 29.), v(-6., 15., -4.), 0.92);
	}
}

fn platform(q: &mut Quarter, at: Vec3, r: f32, light: u32) {
	q.section(at, 0., |q| {
		q.cone(v(0., -10., 0.), r * 0.74, r * 0.51, 18., stone(0x695444));
		q.cone(v(0., -2.4, 0.), r * 0.49, r, 3.7, INK);
		q.cylinder(v(0., -0.38, 0.), r, 0.76, stone(0xc7b58f));
		q.torus(v(0., -0.89, 0.), r - 0.35, 0.22, Quat::IDENTITY, BRASS);
		q.torus(v(0., -1.28, 0.), r - 0.78, 0.085, Quat::IDENTITY, glow(light));
		for i in 0..12 {
			q.section(Vec3::ZERO, i as f32 * TAU / 12., |q| {
				q.beam(v(0., -6., r * 0.54), v(0., -0.79, r * 0.96), 0.71, BRONZE);
			});
		}
	});
}

fn bridge(q: &mut Quarter, a: Vec3, b: Vec3, w: f32, light: u32) {
	let d = b - a;
	let l = d.length();
	q.section(a, d.x.atan2(d.z), |q| {
		q.block(v(0., -0.45, l * 0.5), v(w, 0.86, l), stone(0xdbc498));
		for side in [-1., 1.] {
			let x = side * (w * 0.5 - 0.18);
			// Carry the springings of the arch down to ground at both rims.
			for z in [0., l] {
				q.cone(v(x, -10., z), 1.27, 0.65, 19., stone(0x77604a));
				q.cylinder(v(x, -1.23, z), 0.84, 0.38, BRASS);
			}
			q.block(v(x, 0.32, l * 0.5), v(0.36, 0.71, l), INK);
			q.block(v(x, 0.98, l * 0.5), v(0.26, 0.13, l), BRASS);
			q.block(v(x - side * 0.4, 0., l * 0.5), v(0.08, 0.025, l), glow(light));
			let n = (l / 2.).ceil() as i32;
			let foot = |i: i32| {
				let t = i as f32 / n as f32;
				v(x, -0.92 - 4.8 * (2. * t - 1.).powi(2), t * l)
			};
			for i in 0..n {
				q.beam(foot(i), foot(i + 1), 0.56, stone(0x935732));
				q.beam(foot(i), v(x, 1., foot(i).z), 0.21, BRONZE);
				q.ball(v(x, 1.07, foot(i).z), Vec3::splat(0.13), glow(light));
			}
		}
	});
}

fn arch(q: &mut Quarter, r: f32, light: u32) {
	let up = Quat::from_rotation_x(FRAC_PI_2);
	let at = Vec3::Y * 0.55;
	// Arch springs at the parapet. Segment only the upper half.
	let pt = |i: i32| {
		let t = PI * i as f32 / 24.;
		at + v(t.cos(), t.sin(), 0.) * r
	};
	for i in 0..24 {
		q.beam(pt(i), pt(i + 1), 0.7, if i % 3 == 0 { BRASS } else { INK });
	}
	q.torus(at + Vec3::Y * r, 0.97, 0.18, up, BRASS);
	q.ball(at + Vec3::Y * r, Vec3::splat(0.55), glow(light));
	for s in [-1., 1.] {
		q.cone(v(s * r, 0.91, 0.), 1.05, 0.72, 1.82, stone(0x755034));
	}
}

fn transit_gate(q: &mut Quarter) {
	let at = v(0., 17., -5.);
	let vertical = Quat::from_rotation_x(FRAC_PI_2);
	for (r, w, c) in [
		(16.5, 1.12, INK),
		(17.65, 0.27, BRASS),
		(15.2, 0.25, glow(MINT)),
		(14.7, 0.10, glow(MINT)),
	] {
		q.torus(at, r, w, vertical, c);
	}
	for i in 0..48 {
		let a = TAU * i as f32 / 48.;
		let n = v(a.cos(), a.sin(), 0.);
		let major = i % 6 == 0;
		let rot = Quat::from_rotation_z(a - FRAC_PI_2);
		q.rot(
			at + n * 16.49,
			v(if major { 1.65 } else { 0.41 }, if major { 4.42 } else { 1.95 }, 2.43),
			rot,
			if major { BRASS } else { BONE },
		);
		if major {
			q.ball(at + n * 16.49 + Vec3::Z * 1.3, v(0.5, 0.5, 0.3), glow(MINT));
		}
	}
	for s in [-1., 1.] {
		let yaw = Quat::from_rotation_y(if s > 0. { PI } else { 0. });
		q.blade(v(s * 15., 16., -3.), v(4., 17., 4.4), yaw, BONE);
		q.blade(v(s * 16., 17., -3.), v(3., 18., 4.48), yaw, RED);
		q.blade(v(s * 17., 18., -3.), v(2., 19., 4.55), yaw, INK);
	}
	berth(q, MINT);
}

fn berth(q: &mut Quarter, light: u32) {
	for (r, w, mat) in [(8.8, 0.43, INK), (8.6, 0.15, glow(light)), (6.3, 0.21, BRASS)] {
		q.torus(Vec3::ZERO, r, w, Quat::IDENTITY, mat);
	}
	q.cylinder(Vec3::Y * 0.081, 6.35, 0.16, INK);
	for i in 0..12 {
		q.section(Vec3::ZERO, i as f32 * TAU / 12., |q| {
			q.block(v(0., 0.11, 7.4), v(0.33, 0.2, 1.5), BONE);
		});
	}
}

fn ship(q: &mut Quarter, hull: u32) {
	q.ball(Vec3::ZERO, v(1.45, 0.94, 6.85), hull);
	q.ball(v(0., 0.57, 0.16), v(1.12, 0.86, 2.96), INK);
	q.ball(v(0., 0.71, 0.1), v(1., 0.78, 2.83), 0x217485);
	for s in [-1., 1.] {
		let wing = Quat::from_rotation_y(s * 1.06) * Quat::from_rotation_z(0.12 * s);
		q.rot(v(s * 2.88, 0., 0.3), v(0.85, 0.35, 7.4), wing, BRASS);
		q.blade(
			v(s * 2.2, -0.11, 0.25),
			v(1.49, 4., 0.32),
			Quat::from_rotation_y(s * 1.12) * Quat::from_rotation_x(FRAC_PI_2),
			hull,
		);
		let engine = v(s * 2.43, 0., 0.6);
		q.ball(engine, v(0.79, 0.77, 3.69), INK);
		q.ball(engine - Vec3::Z * 0.65, v(0.84, 0.8, 2.45), hull);
		q.blade(
			engine + v(0., 1.2, 2.),
			v(0.48, 1.65, 0.14),
			Quat::from_rotation_y(-FRAC_PI_2) * Quat::from_rotation_x(0.38),
			hull,
		);
		let nozzle = engine + Vec3::Z * 3.03;
		q.torus(nozzle, 0.58, 0.16, Quat::from_rotation_x(FRAC_PI_2), BRONZE);
		q.ball(nozzle + Vec3::Z * 0.16, v(0.49, 0.49, 0.81), glow(MINT));
		q.ball(v(s * 6.07, 0., 2.1), Vec3::splat(0.2), glow(if s > 0. { DAWN } else { MINT }));
	}
}

fn chapel(q: &mut Quarter, noise: f32, light: u32, c: u32) {
	let height = 16. + noise * 16.;
	q.cylinder(Vec3::Y * 0.7, 6.8, 1.4, stone(0xb27c57));
	q.cone(Vec3::Y * (height * 0.39), 5.8, 2.1, height * 0.78, INK);
	for i in 0..8 {
		q.section(Vec3::ZERO, i as f32 * TAU / 8., |q| {
			let at = v(0., height * 0.5, 4.2);
			q.blade(at, v(2.04, height * 0.52, 1.79), Quat::from_rotation_y(1.25), c);
			q.blade(
				at + Vec3::Z * 0.55,
				v(0.54, height * 0.48, 1.44),
				Quat::from_rotation_y(1.31),
				BRASS,
			);
			q.arc_sail(
				v(0., 8., 5.6),
				v(0., 3.3, 8.4),
				2.2,
				0.74,
				cloth(if i % 2 == 0 { RED } else { JADE }),
			);
			q.cylinder(v(0., 1.65, 8.4), 0.09, 3.3, BRASS);
		});
	}
	for y in [2.3, 5.4, height * 0.69] {
		q.torus(Vec3::Y * y, if y < 6. { 6.55 } else { 5.91 }, 0.21, Quat::IDENTITY, BRASS);
	}
	q.ball(Vec3::Y * height, v(1.5, 3., 1.5), glow(light));
	q.torus(Vec3::Y * height, 4.6, 0.22, Quat::from_rotation_z(0.4), BRASS);
}

fn relic(q: &mut Quarter) {
	q.cone(Vec3::Y * 1.1, 10., 6., 2.2, stone(0x805854));
	let at = Vec3::Y * 17.;
	for i in 0..3 {
		let a = i as f32 * TAU / 3.;
		let rot = Quat::from_rotation_y(a) * Quat::from_rotation_x(1.04);
		q.torus(at, 12. + i as f32, 0.62, rot, BRONZE);
		q.torus(at, 12.7 + i as f32, 0.13, rot, glow(DAWN));
		for j in 0..12 {
			let t = j as f32 * TAU / 12.;
			let center = at + rot * v(t.cos(), 0., t.sin()) * (12. + i as f32);
			q.rock(center, v(1.1, 1.34, 1.21), rot, stone(0x503a43));
			q.ball(center, Vec3::splat(1.12), glow(DAWN));
		}
	}
	q.ball(at, Vec3::splat(6.6), 0x15152b);
	q.torus(at, 6.9, 0.36, Quat::from_rotation_x(FRAC_PI_2), glow(DAWN));
	for i in 0..13 {
		let a = i as f32 * TAU / 13.;
		q.section(Vec3::ZERO, a, |q| {
			let p = v(0., 4.4, 11.);
			q.rock(p, v(1.56, 4.6, 2.8), Quat::from_rotation_x(0.26), stone(0x66404a));
			q.torus(p + Vec3::Y * 4., 1.3, 0.16, Quat::IDENTITY, BRASS);
		});
	}
}

fn tree(q: &mut Quarter, n: f32, eclipse: bool) {
	let h = 3.3 + 2.5 * n;
	q.cone(Vec3::Y * 0.42, 1.29, 1.58, 0.84, stone(0x897566));
	for i in 0..5 {
		let a = i as f32 * 2.4;
		let d = v(a.cos(), 0., a.sin());
		let p = d * 1.15 + Vec3::Y * (h + i as f32 * 0.48);
		q.beam(Vec3::Y * 0.5, p, 0.24, wood(0x46312a));
		q.rock(
			p,
			v(1.99, 1.41, 1.64),
			Quat::from_rotation_y(a),
			if eclipse {
				[0xc54a2b, 0xec802a, 0xc22d27][i % 3]
			} else {
				[0x439682, 0x317867, 0x4c9859][i % 3]
			},
		);
	}
}
