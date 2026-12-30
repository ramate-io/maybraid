//! Court of the Two Suns. A pierced disc crowns the old stair mountain.
//! The much younger blue prayer hall repeats the device at human scale.
use super::*;
use bevy_math::vec3 as v;

const IVORY: u32 = 0xffe1ab;
const COBALT: u32 = 0x33346b;
const JADE: u32 = 0x0a8473;
const RED: u32 = 0xb53926;
const GOLD: u32 = 0xffb826;
const INK: u32 = 0x282536;
const ASH: [u32; 5] = [0x736257, 0x9c7963, 0xb8916b, 0x826c63, 0xa88c72];

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let hash = SeededHash::new(seed);
	q.block(v(0., -2.5, 0.), v(135., 5., 135.), stone(0xc8a37b));
	// The windward side of the old precinct ends on a broken rock shelf.
	for i in 0..42 {
		let t = hash.unit(i + 944);
		let x = -61. + i as f32 * 3.;
		q.rock(
			v(x, 0.4, -62.4),
			v(3.45, 1.3 + 3.6 * t, 3.8),
			Quat::from_rotation_x(t * 0.71),
			stone(ASH[(t * 4.99) as usize]),
		);
	}
	// A long ceremonial avenue runs past the younger foundation.
	q.block(v(-13., 0.035, 43.), v(25., 0.07, 48.), stone(0xe4c69c));
	for s in [-1., 1.] {
		q.block(v(-13. + s * 6., 0.08, 43.), v(0.38, 0.03, 48.), stone(COBALT));
		for i in 0..24 {
			q.rot(
				v(-13. + s * 5.24, 0.083, 20. + 2. * i as f32),
				v(0.7, 0.03, 0.7),
				Quat::from_rotation_y(PI / 4.),
				stone(RED),
			);
		}
	}
	q.section(v(-13., 0., -30.), 0., |q| mountain(q, hash));
	q.section(v(33., 0., 4.), 0., hall);
	// Pilgrim shades sail between standing stones, skipping the broken ones.
	for side in [-1., 1.] {
		let x = -13. + side * 14.;
		for i in 0..6 {
			let z = 15. + 9. * i as f32;
			let broken = hash.unit(200 + i + if side > 0. { 12 } else { 0 }) < 0.18 && i > 0;
			let h = if broken { 3.6 } else { 8.8 };
			let lean = 0.25 * hash.unit(275 + i) - 0.12;
			q.rock(
				v(x, h * 0.43, z),
				v(2.4, h * 0.72, 2.24),
				Quat::from_rotation_z(lean),
				stone(ASH[i as usize % 5]),
			);
			q.cone(v(x, h * 0.5, z), 1.88, 1.1, h, stone(0x83614e));
			if !broken {
				q.torus(
					v(x, h + 0.13, z),
					1.91,
					0.31,
					Quat::from_rotation_z(lean),
					stone(0xb9905d),
				);
				q.ball(v(x, h + 0.43, z), v(2.19, 0.93, 2.27), tile(COBALT));
				q.torus(v(x, h + 0.49, z), 2.19, 0.1, Quat::IDENTITY, glow(0x58daca));
				q.cone(v(x, h + 2.26, z), 0.71, 0.09, 3.3, GOLD);
				if i % 2 == 0 && hash.unit(201 + i + if side > 0. { 12 } else { 0 }) >= 0.18 {
					q.arc_sail(
						v(x, 11.74, z),
						v(x, 11.74, z + 9.),
						2.6,
						2.14,
						cloth(if side > 0. { RED } else { JADE }),
					);
					q.arc_sail(v(x, 11.81, z), v(x, 11.81, z + 9.), 0.28, 2.14, cloth(GOLD));
				}
				for j in 0..4 {
					q.rot(
						v(x - side * 2.14, 3. + j as f32 * 1.4, z),
						v(1.71, 0.89, 0.89),
						Quat::from_rotation_x(PI / 4.),
						tile(JADE),
					);
				}
			}
		}
	}
	// Small stepped adobe houses now inhabit the edges of the precinct.
	for i in 0..7 {
		let z = -54. + i as f32 * 17.;
		q.section(v(-55., 0., z), FRAC_PI_2, |q| house(q, hash, i));
		if i < 3 {
			q.section(v(54., 0., z), -FRAC_PI_2, |q| house(q, hash, i + 7));
		}
	}
	for i in 0..4 {
		let z = 12. + i as f32 * 14.;
		q.section(v(-38. - hash.unit(i) * 2., 0., z), FRAC_PI_2, |q| house(q, hash, 14 + i));
		q.section(v(58., 0., z), -FRAC_PI_2, |q| house(q, hash, 18 + i));
	}
	for i in 0..3 {
		q.section(v(12. + i as f32 * 15., 0., 53. + hash.unit(90 + i) * 4.), PI, |q| {
			house(q, hash, 23 + i)
		});
	}
	q.section(v(31., 0., -47.), 0., north_court);
	paving(q);
	precinct(q, hash);
	q.view("district", v(61., 54., 110.), v(-3., 12., -6.), 0.82);
	q.view("approach", v(-17., 1.83, 52.), v(-3., 14., -10.), 0.91);
	q.view("temple", v(34.1, 3.1, 14.5), v(32.8, 5.25, -2.), 0.99);
}

fn mountain(q: &mut Quarter, hash: SeededHash) {
	// A volcanic plug cut into descending circular terraces. Jointed stone
	// protrudes through the facing, especially on the windward flank.
	for i in 0..6 {
		let y = i as f32 * 4.;
		let r = 31. - i as f32 * 3.6;
		q.cone(v(0., y + 2., 0.), r, r - 1.58, 4., stone(ASH[(i + 1) % 5]));
		q.cylinder(v(0., y + 3.8, 0.), r - 0.9, 0.4, stone(0xe0ac77));
		q.torus(v(0., y + 3.61, 0.), r - 0.94, 0.23, Quat::IDENTITY, stone(0x5c4546));
		let n = 41 - i * 4;
		for k in 0..n {
			let a = k as f32 * TAU / n as f32 + 0.06 * i as f32;
			let dir = v(a.cos(), 0., a.sin());
			if dir.z > 0. && dir.x.abs() * r < 9.3 {
				continue;
			}
			let noise = hash.unit((211 * i + k) as u32);
			let drift = Quat::from_rotation_y(-a) * Quat::from_rotation_z(0.19 + 0.32 * noise);
			let p = dir * (r - 0.91) + Vec3::Y * (y + 1.5);
			q.rock(
				p,
				v(1.31 + noise, 2.4 + noise * 1.7, 2.1 + noise),
				drift,
				stone(ASH[(noise * 4.99) as usize]),
			);
			if noise > 0.78 {
				q.rock(p + dir * 1.6, v(1.24, 1.85, 1.49), drift, stone(0x695559));
			}
		}
	}
	// Tall natural needles were sleeved in glazed copper by later builders.
	for (i, (x, z, h, r)) in [
		(-23., 10., 29., 5.),
		(-17., 16., 18., 4.),
		(-29., 6., 12., 3.6),
		(20., 14., 16., 4.4),
		(24., 9., 23., 4.),
		(30., 3., 12., 3.5),
		(-12., -19., 26., 5.),
		(11., -18., 22., 4.),
	]
	.into_iter()
	.enumerate()
	{
		let at = v(x, h * 0.43, z);
		q.rock(
			at,
			v(r, h * 0.61, r * 1.19),
			Quat::from_rotation_z(0.13 - 0.24 * hash.unit(i as u32)),
			stone(ASH[(i + 3) % 5]),
		);
		q.cone(v(x, h * 0.91, z), r * 0.85, r * 0.44, h * 0.22, tile(COBALT));
		q.torus(v(x, h, z), r * 0.55, 0.23, Quat::IDENTITY, GOLD);
		q.section(v(x, h * 1.02, z), 0., |q| shrine(q, r * 0.106));
	}
	// The flight flares into the court, narrowing as the rock rises.
	for i in 0..120 {
		let h = (i + 1) as f32 * 0.2;
		let z = 55.6 - (i as f32 + 0.5) * 0.35;
		let w = 5.1 + 3.3 * (1. - h / 24.).powi(2);
		q.block(
			v(0., h / 2., z),
			v(2. * w, h, 0.35),
			stone(if i % 10 == 9 { 0xf1ca88 } else { 0xd1aa7d }),
		);
		if i % 4 == 3 {
			for side in [-1., 1.] {
				let t = hash.unit((700 + i) as u32);
				let p = v(side * (w + 0.65), h * 0.5, z + 0.52);
				q.cone(p, 1.62, 0.84, h + 0.67, stone(0x925544));
				q.rock(
					p + Vec3::Y * (h * 0.5 + 0.26),
					v(1.13, 0.71 + t, 1.09),
					Quat::from_rotation_x(0.37),
					stone(0xefbd7c),
				);
				if i % 20 == 19 {
					q.cone(p + Vec3::Y * (h * 0.5 + 1.39), 0.55, 0.22, 1.74, tile(COBALT));
					q.ball(p + Vec3::Y * (h * 0.5 + 2.34), Vec3::splat(0.37), glow(0x4dfff7));
				}
			}
		}
	}
	// The last flight meets a projecting circular landing.
	q.cone(v(0., 22., 6.), 7.6, 7.48, 3.98, stone(0xd1aa7d));
	q.block(v(0., 22., 11.6), v(10.2, 3.96, 4.), stone(0xd1aa7d));
	// The observatory is an armillary, its outer rail inclined toward sunset.
	let focus = v(0., 37., 0.);
	for s in [-1., 1.] {
		q.rock(
			v(9.5 * s, 29., -1.),
			v(2.9, 9.2, 4.5),
			Quat::from_rotation_z(-0.16 * s),
			stone(0x523d41),
		);
		q.cone(v(10.4 * s, 36., -1.), 1.9, 0.16, 15., tile(COBALT));
		q.cone(v(10.4 * s, 44., -1.), 0.39, 0.04, 4., GOLD);
		q.rock(v(3.4 * s, 26., 0.), v(3.3, 5.7, 3.5), Quat::IDENTITY, stone(0x785844));
	}
	sun(q, focus, 8.);
	for (i, (radius, bank, tilt, width)) in
		[(12.6, -0.36, 1.51, 0.45), (14., 0.43, 0.57, 0.32), (16., -0.48, 0.13, 0.18)]
			.into_iter()
			.enumerate()
	{
		let rot = Quat::from_rotation_z(bank) * Quat::from_rotation_x(tilt);
		q.torus(focus, radius, width, rot, if i == 0 { tile(COBALT) } else { GOLD });
		q.torus(focus, radius + width, 0.09, rot, glow(0x40faff));
		for j in 0..12 {
			let a = TAU * (j as f32 + i as f32 * 0.39) / 12.;
			let p = focus + rot * v(a.cos() * radius, 0., a.sin() * radius);
			let r = if j % 4 == 0 { 1.08 } else { 0.36 };
			q.ball(p, Vec3::splat(r), if j % 4 == 0 { tile(JADE) } else { GOLD });
			if j % 4 == 0 {
				q.torus(p, 1.19, 0.09, rot * Quat::from_rotation_x(1.02), GOLD);
			}
		}
	}
}

fn sun(q: &mut Quarter, at: Vec3, r: f32) {
	for i in 0..32 {
		let a = i as f32 * TAU / 32.;
		let axis = v(a.cos(), a.sin(), 0.);
		let rot = Quat::from_rotation_z(a);
		q.rot(
			at + axis * r,
			v(0.16, 0.223, 0.19) * r,
			rot,
			if i % 2 == 0 { GOLD } else { 0xe57e20 },
		);
		q.rot(at + axis * r * 0.875, v(0.08, 0.19, 0.16) * r, rot, JADE);
		if i % 2 == 0 {
			q.rot(at + axis * r * 1.19, v(0.34, 0.1, 0.12) * r, rot, GOLD);
			q.rot(at + axis * r * 0.67, v(0.36, 0.035, 0.04) * r, rot, GOLD);
		}
	}
	q.ball(at, v(0.55, 0.55, 0.18) * r, glow(0xff9e30));
}

// The lapis hall keeps the east and west aisles open for air. A raised
// gallery roof leaves a band of light above the painted archivolts.
fn hall(q: &mut Quarter) {
	q.block(v(0., 0.6, 0.), v(28., 1.2, 34.), stone(0xe6c192));
	for i in 0..6 {
		let h = (i + 1) as f32 * 0.2;
		q.block(v(0., h / 2., 20.3 - i as f32 * 0.6), v(18., h, 0.6), stone(IVORY));
	}
	for s in [-1., 1.] {
		q.block(v(11.8 * s, 1.32, 0.), v(3.4, 0.24, 33.4), stone(IVORY));
		q.block(v(s * 8., 9.95, 0.), v(9., 0.68, 31.), stone(COBALT));
		q.block(v(s * 8., 10.45, 0.), v(10., 0.33, 32.), tile(JADE));
		q.block(v(4. * s, 10., 0.), v(1., 0.8, 31.), wood(0x642922));
		// A high lantern over the nave. Open clerestory and a slot over the icon.
		q.block(v(4. * s, 12.1, 0.), v(1.3, 0.3, 30.8), stone(IVORY));
		q.block(v(4. * s, 12.35, 0.), v(1.45, 0.2, 31.), GOLD);
		q.block(v(4. * s, 12.7, 0.), v(1.85, 0.5, 31.4), tile(COBALT));
		for k in 0..11 {
			let z = 15. - 3. * k as f32;
			q.cylinder(v(s * 4., 11.15, z), 0.21, 1.7, RED);
			q.cylinder(v(s * 4., 11.78, z), 0.33, 0.3, GOLD);
		}
		for i in 0..6 {
			let z = 15. - 6. * i as f32;
			for x in [4. * s, 12. * s] {
				pillar(q, x, z);
			}
			arch(q, v(8. * s, 6.02, z), 4.);
		}
		for i in 0..5 {
			let z = 12. - 6. * i as f32;
			for x in [4. * s, 12. * s] {
				q.section(v(x, 0., z), FRAC_PI_2, |q| arch(q, v(0., 6.02, 0.), 3.));
			}
			// Reed screens behind the low side altars.
			if i % 2 == 1 {
				for j in -5..=5 {
					q.block(
						v(s * 12., 3.38, z + 0.44 * j as f32),
						v(0.16, 3.65, 0.09),
						wood(0x814432),
					);
				}
				q.block(v(s * 12., 5.22, z), v(0.27, 0.22, 5.44), RED);
				q.block(v(s * 11., 1.95, z), v(1.28, 0.78, 4.), stone(COBALT));
				q.block(v(s * 11., 2.4, z), v(1.42, 0.14, 4.2), GOLD);
			}
		}
	}
	for i in 0..6 {
		let z = 15. - 6. * i as f32;
		arch(q, v(0., 6.02, z), 4.);
		q.block(v(0., 10.15, z), v(25., 0.86, 1.2), stone(COBALT));
		q.block(v(0., 10.67, z), v(25.85, 0.22, 1.45), GOLD);
	}
	q.block(v(0., 12.58, 5.1), v(8., 0.53, 20.), tile(JADE));
	q.block(v(0., 12.58, -13.), v(8., 0.53, 4.), tile(JADE));
	for z in [-13., -4., -1., 2., 5., 8., 11., 14.] {
		q.block(v(0., 12.18, z), v(8.6, 0.3, 0.28), wood(RED));
	}
	// Patterned stone cornice and a pair of hanging temple banners.
	for i in -14..=14 {
		let x = i as f32 * 0.83;
		q.rot(
			v(x, 10.14, 15.63),
			v(0.51, 0.51, 0.13),
			Quat::from_rotation_z(PI / 4.),
			if i % 2 == 0 { IVORY } else { JADE },
		);
		q.ball(v(x, 10.14, 15.72), Vec3::splat(0.13), GOLD);
	}
	for s in [-1., 1.] {
		let x = s * 8.;
		q.block(v(x, 7.93, 15.91), v(1.65, 5.5, 0.09), cloth(RED));
		for y in [5.33, 5.57, 9.88] {
			q.block(v(x, y, 15.97), v(1.65, 0.11, 0.05), GOLD);
		}
		q.rot(v(x, 7., 15.99), v(1., 1., 0.06), Quat::from_rotation_z(PI / 4.), GOLD);
		q.rot(v(x, 7., 16.04), v(0.61, 0.61, 0.06), Quat::from_rotation_z(PI / 4.), COBALT);
		for z in [-12., 12.] {
			q.section(v(s * 9.5, 10.6, z), 0., |q| shrine(q, 0.39));
		}
	}
	q.section(v(0., 12.85, 4.), 0., |q| shrine(q, 0.77));
	// A compass poised on the lantern echoes the older star machine.
	let pole = v(0., 25.43, 4.);
	for (r, a) in [(3.29, -0.46), (3.9, 0.55)] {
		let spin = Quat::from_rotation_z(a) * Quat::from_rotation_x(1.01);
		q.torus(pole, r, 0.13, spin, GOLD);
		q.ball(pole + spin * Vec3::X * r, Vec3::splat(0.31), glow(0x7acfee));
	}
	for side in [-1., 1.] {
		// Pennants scoop up from the corner kiosks to the central drum.
		let mast = v(side * 9.5, 17.05, 12.);
		let center = v(side * 2.48, 20.1, 4.);
		q.arc_sail(mast, center, 1.55, 3.8, cloth(RED));
		q.arc_sail(mast + Vec3::Y * 0.04, center + Vec3::Y * 0.04, 0.22, 3.8, cloth(GOLD));
		q.arc_sail(v(side * 9.5, 17.05, -12.), center, 1.22, 3.6, cloth(IVORY));
	}
	altar(q);
}

fn pillar(q: &mut Quarter, x: f32, z: f32) {
	for (y, h, a, b, c) in [
		(1.2, 0.42, 0.91, 0.91, stone(COBALT)),
		(1.62, 0.23, 0.83, 0.66, stone(IVORY)),
		(1.85, 0.15, 0.66, 0.66, GOLD),
		(2., 2.85, 0.56, 0.42, stone(IVORY)),
		(4.85, 0.2, 0.49, 0.53, RED),
		(5.05, 0.14, 0.59, 0.59, GOLD),
		(5.19, 0.5, 0.52, 0.78, JADE),
		(5.69, 0.11, 0.78, 0.78, GOLD),
	] {
		q.cone(v(x, y + h * 0.5, z), a, b, h, c);
	}
	q.block(v(x, 5.91, z), v(1.48, 0.22, 1.48), stone(COBALT));
	for j in 0..8 {
		let a = TAU * j as f32 / 8.;
		let d = v(a.cos(), 0., a.sin());
		q.beam(v(x, 2., z) + d * 0.55, v(x, 3.12, z) + d * 0.495, 0.07, RED);
		q.ball(v(x, 3.12, z) + d * 0.495, Vec3::splat(0.088), GOLD);
	}
}

fn arch(q: &mut Quarter, at: Vec3, r: f32) {
	for i in 0..17 {
		let angle = PI * (i as f32 + 0.5) / 17.;
		let dir = v(angle.cos(), angle.sin(), 0.);
		let rot = Quat::from_rotation_z(angle);
		let key = i == 8;
		let c = if key {
			GOLD
		} else if i % 2 == 0 {
			stone(COBALT)
		} else {
			stone(IVORY)
		};
		q.rot(
			at + dir * (r - 0.15),
			v(if key { 0.9 } else { 0.61 }, r * 0.2, if key { 1.3 } else { 0.86 }),
			rot,
			c,
		);
		q.rot(at + dir * (r - 0.48), v(0.15, r * 0.18, 0.98), rot, JADE);
	}
	// Corbelled infill under the impost beam, with a gilt rosette in each spandrel.
	for s in [-1., 1.] {
		for j in 0..5 {
			let w = r / 5.;
			let dx = w * (j as f32 + 0.5);
			let low = ((r + 0.1).powi(2) - (dx - w * 0.5).powi(2)).sqrt();
			if low < 3.99 {
				q.block(at + v(s * dx, (4. + low) / 2., 0.), v(w, 4. - low, 0.6), stone(0xbd6038));
			}
		}
		q.rot(
			at + v(r * s * 0.85, 3.36, 0.),
			v(0.68, 0.68, 0.69),
			Quat::from_rotation_z(PI / 4.),
			GOLD,
		);
	}
}

// A circular pavilion under a ribbed, glazed, bell-shaped crown. The profile
// deliberately changes slope twice, breaking up the skyline against the stair.
fn shrine(q: &mut Quarter, k: f32) {
	q.ball(v(0., 10.71, 0.) * k, v(4.22, 3.72, 4.22) * k, tile(0x146688));
	for (height, r) in [(6.53, 5.46), (8.82, 4.21), (14.42, 1.45)] {
		q.torus(Vec3::Y * height * k, r * k, 0.18 * k, Quat::IDENTITY, GOLD);
	}
	for (y, h, a, b, c) in [
		(0., 0.64, 5., 5., stone(COBALT)),
		(0.64, 0.3, 4.75, 4.45, GOLD),
		(0.94, 0.41, 4.45, 4.45, stone(IVORY)),
		(5.65, 0.44, 4.55, 4.85, RED),
		(6.09, 0.3, 4.85, 5.3, GOLD),
		(6.39, 0.52, 5.32, 5.75, tile(COBALT)),
		(6.91, 1.84, 5.75, 4.25, tile(JADE)),
		(8.75, 0.32, 4.32, 4., GOLD),
		(9.07, 1.1, 3.95, 4.25, tile(COBALT)),
		(10.17, 1.9, 4.25, 3.62, tile(0x2163a0)),
		(12.07, 2.1, 3.62, 1.5, tile(0x2163a0)),
		(14.17, 1.3, 1.5, 0.47, tile(COBALT)),
		(15.47, 0.43, 0.79, 0.79, GOLD),
		(15.9, 3.8, 0.48, 0.06, GOLD),
	] {
		q.cone(v(0., y + h / 2., 0.) * k, a * k, b * k, h * k, c);
	}
	for j in 0..12 {
		let theta = j as f32 * TAU / 12.;
		let dir = v(theta.cos(), 0., theta.sin());
		let pos = dir * 3.94;
		for (y, h, r, c) in
			[(1.35, 0.42, 0.49, RED), (1.77, 3.37, 0.3, stone(IVORY)), (5.14, 0.51, 0.5, JADE)]
		{
			q.cylinder((pos + Vec3::Y * (y + h / 2.)) * k, r * k, h * k, c);
		}
		let rib = |y: f32, r: f32| (dir * r + Vec3::Y * y) * k;
		for ((y, a), (h, b)) in [
			((6.95, 5.76), (8.75, 4.25)),
			((9.07, 3.95), (10.17, 4.25)),
			((10.17, 4.25), (12.07, 3.62)),
			((12.07, 3.62), (14.17, 1.5)),
			((14.17, 1.5), (15.47, 0.47)),
		] {
			q.beam(rib(y, a), rib(h, b), 0.135 * k, GOLD);
		}
		q.ball(rib(6.52, 5.46), Vec3::splat(0.26 * k), GOLD);
	}
	for (h, r) in [(16.48, 0.65), (17.67, 0.38), (18.7, 0.25)] {
		q.ball(v(0., h * k, 0.), Vec3::splat(r * k), GOLD);
	}
}

fn altar(q: &mut Quarter) {
	// The light shaft through the open bay falls on a suspended bronze sun.
	q.block(v(0., 5.48, -15.), v(23., 8.56, 0.64), stone(COBALT));
	for i in -5..=5 {
		let x = i as f32 * 1.85;
		q.block(v(x, 5.48, -14.63), v(0.08, 8.4, 0.12), GOLD);
		for j in 0..4 {
			let y = 2.55 + j as f32 * 1.91;
			q.rot(
				v(x + 0.87, y, -14.59),
				v(1.03, 1.03, 0.12),
				Quat::from_rotation_z(PI / 4.),
				JADE,
			);
			q.ball(v(x + 0.87, y, -14.48), Vec3::splat(0.19), GOLD);
		}
	}
	for i in 0..4 {
		let w = 8. - 0.9 * i as f32;
		q.block(
			v(0., 1.31 + 0.22 * i as f32, -8.7),
			v(w, 0.22, w),
			stone(if i % 2 == 0 { IVORY } else { COBALT }),
		);
	}
	q.block(v(0., 2.55, -8.7), v(4., 0.95, 1.8), stone(RED));
	q.block(v(0., 3.1, -8.7), v(4.3, 0.18, 2.), GOLD);
	for x in [-0.92, 0.92] {
		q.cone(v(x, 3.51, -8.7), 0.42, 0.22, 0.68, GOLD);
	}
	sun(q, v(0., 5.7, -8.7), 2.05);
	q.light(v(0., 5.45, -7.8), 0xffad45, 82000., 13.);
	q.light(v(0., 7.1, 3.), 0xffdfa2, 105000., 14.);
	// A dyed runner, gilt borders and alternating serrated lozenges.
	q.block(v(0., 1.22, 5.65), v(3.5, 0.04, 20.4), cloth(0x9b2325));
	for s in [-1., 1.] {
		for x in [1.41, 1.64] {
			q.block(v(x * s, 1.249, 5.65), v(0.056, 0.018, 20.4), GOLD);
		}
	}
	for i in 0..9 {
		for (j, c) in [GOLD, COBALT, IVORY, RED].into_iter().enumerate() {
			let w = 1.36 - 0.33 * j as f32;
			q.rot(
				v(0., 1.248 + j as f32 * 0.006, -3. + 2.2 * i as f32),
				v(w, 0.013, w),
				Quat::from_rotation_y(PI / 4.),
				c,
			);
		}
	}
	// Individual wooden prayer stools, knee cushions and desks of votives.
	for s in [-1., 1.] {
		for i in 0..5 {
			let z = i as f32 * 2.6 - 0.5;
			let x = s * 2.72;
			for dx in [-0.42, 0.42] {
				q.block(v(x + dx, 1.405, z), v(0.13, 0.41, 0.58), wood(0x784036));
			}
			q.block(v(x, 1.65, z), v(1.23, 0.12, 0.64), wood(0x693021));
			q.block(v(x, 1.71, z + 0.32), v(1.23, 0.04, 0.05), GOLD);
			q.ball(v(x, 1.76, z), v(0.55, 0.13, 0.32), cloth(if i % 2 == 0 { RED } else { JADE }));
		}
		for z in [-3.6, 3., 9.] {
			let x = s * 5.85;
			for dx in [-0.8, 0.8] {
				q.block(v(x + dx, 1.67, z), v(0.2, 0.94, 0.72), wood(0x74382b));
			}
			q.block(v(x, 2.21, z), v(2.25, 0.14, 0.97), wood(0x582822));
			q.block(v(x, 1.98, z + 0.5), v(1.43, 0.62, 0.03), cloth(RED));
			for j in -2..=2 {
				let p = v(x + j as f32 * 0.39, 2.28, z);
				q.cone(p + Vec3::Y * 0.1, 0.08, 0.17, 0.2, GOLD);
				q.ball(p + Vec3::Y * 0.26, v(0.064, 0.14, 0.064), glow(0xffc950));
			}
		}
		// Chains, painted lanterns, suspended fringes.
		for z in [-4., 2., 8.] {
			let p = v(2.49 * s, 4.8, z);
			q.beam(p, p + Vec3::Y * 7.4, 0.035, wood(INK));
			q.ball(p, v(0.34, 0.55, 0.34), glow(0xff9931));
			for sign in [-1., 1.] {
				q.cylinder(p + Vec3::Y * (sign * 0.42), 0.32, 0.13, GOLD);
			}
			q.cone(p - Vec3::Y * 0.78, 0.11, 0.03, 0.63, RED);
			q.light(p, 0xff8d39, 7200., 5.5);
		}
	}
}

// Family compounds are narrow across the lane. The upper room leaves a
// drying terrace under a reed awning. Its colours echo the prayer hall.
fn house(q: &mut Quarter, hash: SeededHash, id: u32) {
	let yaw = (hash.unit(id + 5021) - 0.5) * 0.47;
	q.section(Vec3::ZERO, yaw, |q| {
		if id % 3 == 0 {
			adobe(q, hash, id);
		} else {
			let sample = |j: u32| hash.unit(3317 + id * 13 + j);
			let h = 3.95 + sample(0) * 4.8;
			let plaster = [0xe6ac70, 0xec8855, 0xffdda6, 0xc2785a][(sample(1) * 3.999) as usize];
			let enamel = [JADE, COBALT, RED, 0x28678c][(sample(2) * 3.999) as usize];
			q.cone(v(0., h / 2., 0.), 4.53, 3.62, h, plaster);
			q.cone(v(0., 0.46, 0.), 4.76, 4.55, 0.92, stone(0x835751));
			q.ball(v(0., h - 0.31, 0.), v(3.93, 2.5 + sample(3), 3.93), tile(enamel));
			q.torus(v(0., h - 0.32, 0.), 3.96, 0.21, Quat::IDENTITY, IVORY);
			q.torus(v(0., h - 0.66, 0.), 3.82, 0.14, Quat::IDENTITY, enamel);
			q.cone(v(0., h + 2.94, 0.), 0.44, 0.03, 2.7, GOLD);
			q.ball(v(0., h + 3.62, 0.), Vec3::splat(0.32), glow(0xffd65c));
			for j in 1..12 {
				let a = TAU * j as f32 / 12.;
				q.section(Vec3::ZERO, a, |q| {
					q.ball(v(0., h - 1.63, 3.9), v(0.46, 0.66, 0.14), INK);
					q.torus(
						v(0., h - 1.63, 3.97),
						0.53,
						0.088,
						Quat::from_rotation_x(FRAC_PI_2),
						IVORY,
					);
				});
			}
			// Doorways sheltered beneath indigo or madder dyed awnings.
			q.ball(v(0., 1., 4.35), v(1.12, 1.75, 0.42), wood(0x663325));
			q.ball(v(0., 0.91, 4.51), v(0.9, 1.57, 0.36), INK);
			q.arc_sail(v(0., 3.14, 3.61), v(0., 2.54, 6.38), 3.5, 0.36, cloth(enamel));
			for side in [-1., 1.] {
				q.beam(v(side * 1.59, 0., 6.1), v(side * 1.66, 2.72, 6.38), 0.12, wood(0x76472c));
			}
			// A smaller attached kiln pod, with the slanted cowl turned out of the wind.
			let offset = v(3.21, 0., -2.2);
			q.cone(offset + Vec3::Y * 1.53, 2.52, 2.19, 3.06, IVORY);
			q.ball(offset + Vec3::Y * 3., v(2.3, 1.81, 2.3), tile(0xb3543c));
			q.rock(
				offset + Vec3::Y * 4.5,
				v(0.68, 1.26, 0.71),
				Quat::from_rotation_z(0.31),
				stone(0xd69f6c),
			);
			q.torus(offset + Vec3::Y * 2.94, 2.3, 0.14, Quat::IDENTITY, enamel);
		}
	});
}

fn adobe(q: &mut Quarter, hash: SeededHash, id: u32) {
	let t = |j: u32| hash.unit(500 + id * 41 + j);
	let w = 8.5 + 3.7 * t(0);
	let h = 3.4 + t(1);
	let c = [0xf2c58a, 0xe58459, 0xf5d7aa, 0xce744b, 0xffdeaf][(t(2) * 4.999) as usize];
	let plaster = [0xebaf7b, 0xd97c52, 0xffedc3][(t(3) * 2.999) as usize];
	let dye = [RED, COBALT, JADE, 0xff9b23][(t(4) * 3.999) as usize];
	let beam = wood(0x704032);
	q.block(v(0., 0.36, 0.), v(w + 0.4, 0.72, 8.3), stone(0x9f7858));
	q.block(v(0., (h + 0.7) * 0.5, 0.), v(w, h - 0.7, 8.), c);
	q.block(v(0., h, 0.), v(w + 0.55, 0.37, 8.6), plaster);
	q.block(v(0., h - 0.24, 0.), v(w + 0.26, 0.14, 8.22), dye);
	// Twin shutters flank a timber portal with a transom.
	q.block(v(0., 1.24, 4.08), v(1.84, 2.48, 0.19), beam);
	q.block(v(0., 1.14, 4.2), v(1.42, 2.28, 0.08), wood(0x452936));
	q.block(v(0., 2.54, 4.11), v(2.32, 0.19, 0.37), dye);
	for s in [-1., 1.] {
		let x = s * w * 0.31;
		q.block(v(x, 1.86, 4.08), v(1.64, 1.55, 0.17), INK);
		for dx in [-0.86, 0., 0.86] {
			q.block(v(x + dx, 1.86, 4.21), v(0.12, 1.55, 0.11), beam);
		}
		for y in [1.1, 2.62] {
			q.block(v(x, y, 4.12), v(2.17, 0.16, 0.42), plaster);
		}
		q.block(v(x + s * 1.23, 1.86, 4.09), v(0.62, 1.37, 0.18), wood(dye));
		q.block(v(s * 2.12, 1.13, 5.96), v(0.15, 2.26, 0.15), beam);
		q.block(v(s * (w * 0.5 - 0.1), h + 0.51, 0.), v(0.28, 0.82, 8.2), plaster);
		q.block(v(s * w * 0.33, h + 0.51, 3.94), v(w * 0.34, 0.82, 0.34), plaster);
		// Narrow vents in the gable ends.
		for z in [-2.6, 0., 2.6] {
			q.block(v(s * (w / 2.), 2.15, z), v(0.1, 1.25, 0.62), INK);
			q.block(v(s * (w / 2.), 2.85, z), v(0.31, 0.16, 0.99), beam);
		}
	}
	for j in -3..=3 {
		let color = if j % 2 == 0 { dye } else { IVORY };
		q.rot(
			v(j as f32 * 0.7, 2.59, 5.05),
			v(0.71, 0.09, 2.4),
			Quat::from_rotation_x(0.32),
			cloth(color),
		);
		q.block(v(j as f32 * 0.7, 2.11, 6.15), v(0.7, 0.27, 0.05), cloth(color));
	}
	if t(5) > 0.22 {
		let a = 2.4 + t(6) * 2.5;
		let x = (t(7) - 0.5) * w * 0.25;
		q.block(v(x, h + a / 2., -1.24), v(w * 0.69, a, 5.4), plaster);
		q.block(v(x, h + a, -1.24), v(w * 0.69 + 0.56, 0.31, 5.89), c);
		q.block(v(x, h + a - 0.34, -1.24), v(w * 0.69 + 0.14, 0.28, 5.54), beam);
		for i in -1..=1 {
			q.block(v(x + i as f32 * 1.7, h + a * 0.49, 1.49), v(0.84, a * 0.52, 0.1), INK);
		}
		for i in -4..=4 {
			q.block(v(x + i as f32 * w * 0.077, h + a - 0.4, 1.68), v(0.25, 0.26, 0.78), beam);
		}
		if t(8) > 0.49 {
			q.block(v(x, h + a + 0.52, -1.25), v(4.6, 1., 4.6), c);
			q.ball(v(x, h + a + 1., -1.25), v(2.32, 1.94, 2.32), tile(dye));
			q.cone(v(x, h + a + 3.25, -1.25), 0.26, 0.02, 1.1, GOLD);
		}
	}
	// Finished jars and drying strips make the rooftop parapets legible.
	for j in 0..4 {
		let x = w * (j as f32 - 1.5) * 0.138;
		let base = h + if j % 3 == 0 { 0.9 } else { 0.18 };
		let z = if j % 3 == 0 { 3.94 } else { 2.94 };
		let r = 0.23 + t(12 + j) * 0.19;
		q.ball(
			v(x, base + r, z),
			v(r, 1.14 * r, r),
			tile(if j % 2 == 0 { 0xbd5834 } else { JADE }),
		);
		q.cylinder(v(x, base + 2.13 * r, z), r * 0.54, r * 0.35, tile(0xb35531));
	}
	q.block(v(w * 0.32, h + 0.19, 4.15), v(w * 0.18, 1.42, 0.07), cloth(dye));
}

// The high drum is the last of three builds above a much older circular
// plinth. The builders left the split black gate standing at the lower stair.
fn north_court(q: &mut Quarter) {
	for i in 0..4 {
		let r = 12. - i as f32;
		q.cone(v(0., 1. + 2. * i as f32, 0.), r + 0.64, r, 2., stone(ASH[i]));
		q.torus(v(0., 1.87 + 2. * i as f32, 0.), r + 0.12, 0.24, Quat::IDENTITY, stone(IVORY));
	}
	for i in 0..40 {
		let h = (i + 1) as f32 * 0.2;
		q.block(v(0., h / 2., 25.1 - i as f32 * 0.4), v(5.75, h, 0.4), stone(0xedbc7b));
	}
	for s in [-1., 1.] {
		for i in 0..3 {
			let z = 25. - i as f32 * 5.;
			let h = 10. + i as f32 * 1.8;
			q.block(v(s * 4.8, h / 2., z), v(2.7, h, 2.78), stone(0x52454b));
			q.block(v(s * 4.8, h + 0.34, z), v(3.2, 0.68, 3.2), stone(0xb78756));
			q.block(v(s * 3.4, h + 1.48, z), v(6.1, 1.6, 3.), stone(0x635054));
			q.block(v(s * 4.8, h - 2.1, z + 1.41), v(1.76, 3.36, 0.12), stone(0x943e29));
			q.rot(
				v(s * 4.8, h - 2.1, z + 1.48),
				v(1., 1., 0.12),
				Quat::from_rotation_z(PI / 4.),
				GOLD,
			);
		}
	}
	q.section(v(0., 8., 0.), 0., |q| shrine(q, 1.38));
}

// The rosette in the flagstones sets out the path to the later sanctuary.
fn paving(q: &mut Quarter) {
	q.block(v(25., 0.038, 32.5), v(46., 0.076, 22.), stone(0xdab189));
	q.block(v(10., 0.04, 13.), v(11., 0.08, 18.), stone(0xe5bf88));
	for i in 0..5 {
		let r = [9., 8.56, 8.14, 7.88, 5.82][i];
		q.cylinder(
			v(33., 0.08 + i as f32 * 0.01, 34.),
			r,
			0.02,
			stone([COBALT, IVORY, RED, IVORY, 0xe0b37e][i]),
		);
	}
	for i in 0..24 {
		let a = TAU * i as f32 / 24.;
		let dir = v(a.cos(), 0., -a.sin());
		let center = v(33., 0.126, 34.);
		q.rot(
			center + dir * 6.92,
			v(1.2, 0.02, 1.2),
			Quat::from_rotation_y(a + PI / 4.),
			stone(if i % 2 == 0 { JADE } else { RED }),
		);
		if i % 2 == 0 {
			q.rot(
				center + dir * 3.83,
				v(3.46, 0.028, 0.44),
				Quat::from_rotation_y(a),
				stone(COBALT),
			);
			q.rot(
				center + dir * 5.24,
				v(0.86, 0.04, 0.86),
				Quat::from_rotation_y(a + PI / 4.),
				stone(RED),
			);
		}
	}
	q.cylinder(v(33., 0.143, 34.), 2.3, 0.018, stone(COBALT));
	q.cylinder(v(33., 0.157, 34.), 1.83, 0.019, stone(GOLD));
	for s in [-1., 1.] {
		let x = 33. + s * 12.;
		for z in [25., 41.] {
			q.cylinder(v(x, 0.38, z), 1.32, 0.6, stone(COBALT));
			q.cone(v(x, 1.87, z), 0.84, 0.52, 2.38, stone(IVORY));
			q.cylinder(v(x, 3.23, z), 0.82, 0.34, stone(RED));
			q.cone(v(x, 3.88, z), 0.59, 0.02, 1., GOLD);
		}
	}
}

// The circuit follows the rock ledge. The gate opening shares the centre
// line of the processional pavement all the way to the stair.
fn precinct(q: &mut Quarter, hash: SeededHash) {
	for (z, yaw, x, len) in [
		(65., 0., -42.5, 45.),
		(65., 0., 29.5, 71.),
		(-65., PI, 0., 130.),
		(0., FRAC_PI_2, 65., 130.),
		(0., -FRAC_PI_2, -65., 130.),
	] {
		q.section(v(x, 0., z), yaw, |q| {
			q.block(v(0., 1.46, 0.), v(len, 2.92, 1.34), stone(0xb57e59));
			q.block(v(0., 0.41, 0.), v(len, 0.82, 1.68), stone(0x825949));
			q.block(v(0., 2.79, 0.), v(len, 0.17, 1.45), JADE);
			q.block(v(0., 3.06, 0.), v(len, 0.31, 1.63), stone(0xf0c888));
			let bays = (len / 9.).ceil() as usize;
			for j in 1..bays {
				let x = len * (j as f32 / bays as f32 - 0.5);
				q.cone(v(x, 1.84, 0.), 1.46, 0.94, 3.68, stone(0xaa7050));
				q.torus(v(x, 3.55, 0.), 1., 0.13, Quat::IDENTITY, GOLD);
				q.ball(v(x, 3.67, 0.), v(1.13, 0.71, 1.13), tile(COBALT));
			}
		});
	}
	for s in [-1., 1.] {
		for z in [-64., 64.] {
			q.section(v(64. * s, 0., z), 0., |q| {
				q.cone(v(0., 2.54, 0.), 3.43, 2.63, 5.08, stone(0xaf754b));
				q.section(v(0., 5.08, 0.), 0., |q| shrine(q, 0.51));
			});
		}
		q.section(v(-13. + s * 7., 0., 64.9), 0., |q| {
			q.cone(v(0., 3.68, 0.), 2.55, 2.12, 7.36, stone(0xc98753));
			for y in [1.07, 5.83, 7.15] {
				q.torus(v(0., y, 0.), 2.54 - y * 0.05, 0.17, Quat::IDENTITY, JADE);
			}
			q.section(v(0., 7.36, 0.), 0., |q| shrine(q, 0.465));
		});
		// These trees root in raised cisterns beyond the mosaic border.
		for i in 0..5 {
			let id = i + if s > 0. { 30 } else { 0 };
			let p = v(-13. + s * 10.31, 0.07, 19.5 + 9. * i as f32);
			q.section(p, 0., |q| orchard_tree(q, hash, id));
		}
		for i in 0..3 {
			let p = v(33. + s * 15., 0., 27. + 7. * i as f32);
			q.section(p, 0., |q| orchard_tree(q, hash, 100 + i + if s > 0. { 10 } else { 0 }));
		}
	}
	// A bronze half-ring and an unbroken procession beneath it.
	for i in 0..23 {
		let a = (i as f32 + 0.5) * PI / 23.;
		let r = v(a.cos(), a.sin(), 0.);
		let p = v(-13., 5.86, 64.9);
		q.rot(
			p + r * 5.9,
			v(1.37, 0.92, 2.12),
			Quat::from_rotation_z(a),
			stone(if i % 2 == 0 { IVORY } else { COBALT }),
		);
		q.rot(p + r * 5.16, v(0.19, 0.74, 2.24), Quat::from_rotation_z(a), GOLD);
	}
	q.torus(v(-13., 12.35, 64.9), 1.44, 0.17, Quat::from_rotation_x(FRAC_PI_2), GOLD);
	q.ball(v(-13., 12.35, 64.9), Vec3::splat(0.72), glow(0x50ecc9));
}

fn orchard_tree(q: &mut Quarter, hash: SeededHash, id: u32) {
	let t = |j: u32| hash.unit(2011 + id * 25 + j);
	q.cone(v(0., 0.46, 0.), 1.14, 1.42, 0.92, stone(0xcc7045));
	q.torus(v(0., 0.81, 0.), 1.4, 0.13, Quat::IDENTITY, JADE);
	q.cylinder(v(0., 0.94, 0.), 1.29, 0.07, stone(0x635239));
	let fork = v(t(0) - 0.5, 3.16 + 1.23 * t(1), t(2) - 0.5);
	q.beam(Vec3::Y * 0.91, fork, 0.39, wood(0x734838));
	let warm = t(3) > 0.75;
	for j in 0..7 {
		let a = j as f32 * 2.4 + t(4);
		let dir = v(a.cos(), 0., a.sin());
		let p = fork + dir * (0.72 + 1.24 * t(5 + j)) + Vec3::Y * (0.52 + t(12 + j) * 1.32);
		q.beam(fork - Vec3::Y * 0.5, p, 0.176, wood(0x704034));
		let c = if warm { [0xa65424, 0xed8a26, 0xffbb39] } else { [0x29634b, 0x538b42, 0x83ac47] };
		q.rock(p, v(1.52, 1.21, 1.67), Quat::from_rotation_y(a), c[j as usize % 3]);
	}
	q.rock(
		fork + Vec3::Y * 2.48,
		v(1.84, 1.43, 1.67),
		Quat::from_rotation_z(0.29),
		if warm { 0xffbf4b } else { 0xa7bc4e },
	);
}
