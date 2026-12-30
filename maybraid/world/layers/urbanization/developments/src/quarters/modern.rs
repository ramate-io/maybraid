//! Palm Court. A shaded boulevard leads to a stepped civic tower.
//! Shop arcades share their address with workrooms and balcony flats above.
const LIME: u32 = 0xffedcc;
const CHALK: u32 = 0xfff5df;
const OCEAN: u32 = 0x117d86;
const SHADE: u32 = 0x214353;
const TEAK: u32 = 0x99532e;
const BRASS: u32 = 0xe6a035;
const GUAVA: u32 = 0xe95b38;
const LAGOON: u32 = 0x4ca8a0;
const INK: u32 = 0x232b34;
const PAPAYA: u32 = 0xf6b63e;
const FERN: u32 = 0x24744b;
const STOREY: f32 = 3.8;

use super::*;

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let hash = SeededHash::new(seed);
	q.block(vec3(0., -3.09, 0.), vec3(168., 5.82, 168.), stone(0x56575a));
	// Cross streets interrupt the promenades, with a split carriageway at the centre.
	for (x, w) in [(-63., 38.), (-23., 26.), (23., 26.), (63., 38.)] {
		for (z, d) in [(-68., 28.), (-31., 30.), (1., 18.), (31., 26.), (67., 30.)] {
			q.block(vec3(x, -0.1, z), vec3(w, 0.2, d), stone(0xe1c9a6));
			for side in [-1., 1.] {
				q.block(vec3(x + side * (w * 0.5 - 0.22), -0.04, z), vec3(0.42, 0.12, d), LIME);
			}
		}
	}
	for i in -13..=13 {
		let p = i as f32 * 6.;
		for x in [-40., -6., 6., 40.] {
			q.block(vec3(x, -0.17, p), vec3(0.13, 0.025, 2.9), LIME);
		}
		for z in [-50., -12., 14., 48.] {
			q.block(vec3(p, -0.165, z), vec3(2.9, 0.02, 0.12), LIME);
		}
	}
	for z in [-8.9, 10.9, 17.1, 44.9] {
		for i in -9..=9 {
			q.block(vec3(i as f32, -0.14, z), vec3(0.56, 0.035, 1.5), CHALK);
		}
	}
	for z in [1., 30.] {
		let len = 16.;
		q.block(vec3(0., -0.04, z), vec3(4., 0.28, len), LIME);
		q.block(vec3(0., 0.11, z), vec3(3.45, 0.1, len - 0.6), FERN);
		for side in [-1., 1.] {
			palm(q, vec3(0., 0.12, z + side * (len * 0.5 - 2.)), 4.8 + 0.6 * side);
		}
	}
	for side in [-1., 1.] {
		let office = side < 0.;
		let face = if office { OCEAN } else { GUAVA };
		q.section(vec3(23. * side, 0., 1.), 0., |q| {
			terrace(q, if office { 7 } else { 5 }, face, true);
			q.section(vec3(0., STOREY, 0.), 0., |q| suite(q, office));
		});
		for z in [-44., -29., -19., -5., 7., 20., 29., 39., 57., 68., 78.] {
			let p = vec3(11.3 * side, 0., z);
			q.cylinder(p + Vec3::Y * 0.22, 1.06, 0.44, LIME);
			palm(q, p + Vec3::Y * 0.4, 4.4 + hash.unit((z + 50.) as u32) * 1.9);
		}
		for z in [-39., -23., -2., 21., 36., 55.] {
			let at = vec3(10.3 * side, 0., z);
			q.cylinder(at + Vec3::Y * 1.8, 0.065, 3.6, INK);
			q.beam(at + Vec3::Y * 3.6, at + vec3(-1.6 * side, 3.95, 0.), 0.11, INK);
			q.ball(at + vec3(-1.6 * side, 3.88, 0.), vec3(0.36, 0.14, 0.19), glow(0xffd071));
		}
		for (i, (x, z)) in [
			(23., -32.),
			(62., -32.),
			(62., 1.),
			(62., 31.),
			(62., 66.),
			(23., 66.),
			(62., -68.),
			(23., -68.),
		]
		.into_iter()
		.enumerate()
		{
			let salt = i as u32 + if office { 100 } else { 20 };
			let floors = if z > 50. { 3 } else { 4 + (hash.unit(salt) * 6.) as usize };
			let color = [OCEAN, BRASS, GUAVA, LAGOON][(hash.unit(salt + 200) * 3.99) as usize];
			let at = vec3(x * side, 0., z);
			let face_lane = if x > 55. && z != 1. { -side * FRAC_PI_2 } else { 0. };
			q.section(at, face_lane, |q| {
				if i == 0 || i == 3 || i == 6 || i == 1 {
					heliotrope(q, floors + if i == 0 { 2 } else { 0 }, color, side);
				} else {
					terrace(q, floors, color, false);
				}
			});
		}
		q.section(vec3(24. * side, 0., 32.), 0., |q| {
			terrace(q, 2, if office { PAPAYA } else { OCEAN }, false)
		});
	}
	// A terminating plaza with a cascade and a gilded finial.
	q.block(vec3(0., -0.08, -35.), vec3(21., 0.22, 23.), stone(0xe9cfaa));
	q.section(vec3(0., 0.03, -36.), 0., crown);
	q.block(vec3(0., -0.1, -68.), vec3(20., 0.2, 28.), stone(0xe1c9a6));
	q.section(vec3(0., 0., -67.), 0., |q| terrace(q, 8, LAGOON, false));
	q.section(vec3(0., 0., -19.), 0., fountain);
	for (x, z, tint) in [
		(-8.4, 2., PAPAYA),
		(8.4, -5., LAGOON),
		(-8.4, -21., CHALK),
		(-8.4, 34., GUAVA),
		(8.4, 39., CHALK),
		(-38., 28., OCEAN),
		(38., -2., GUAVA),
	] {
		q.section(vec3(x, -0.18, z), if x > 0. { PI } else { 0. }, |q| runabout(q, tint));
	}
	// Commuters bank above the median in the same direction as the traffic.
	for (p, yaw, tint) in [
		(vec3(-2.8, 10.1, 4.), -0.25, GUAVA),
		(vec3(6.2, 13.9, -10.), PI - 0.28, LAGOON),
		(vec3(0.6, 19., -19.), 0.39, PAPAYA),
		(vec3(13., 24., 29.), -1.2, LAGOON),
	] {
		q.section(p, yaw, |q| skimmer(q, tint));
	}
	q.view("city", vec3(25., 38., 51.), vec3(-3., 17., -15.), 1.02);
	q.view("avenue", vec3(5., 1.68, 25.), vec3(-1., 12.5, -21.), 1.12);
	for (name, x) in [("office", -23.), ("apartment", 23.)] {
		q.view(name, vec3(x + 3.9, STOREY + 1.58, 5.2), vec3(x - 0.65, STOREY + 1.28, 0.), 1.03);
	}
}

fn palm(q: &mut Quarter, at: Vec3, h: f32) {
	let phase = at.z * h;
	let wind = vec3(phase.cos(), 0., phase.sin()) * 0.51;
	// Segmented, gently bowed stems and arching fronds.
	for i in 0..8 {
		let t = (i as f32 + 0.5) / 8.;
		let r = 0.21 - 0.09 * t;
		q.cone(at + Vec3::Y * h * t + wind * t * t, r, r * 0.89, h / 8. + 0.1, wood(0x865031));
	}
	let top = at + Vec3::Y * h + wind;
	for i in 0..11 {
		let a = TAU * i as f32 / 11. + phase;
		let d = vec3(a.cos(), 0., a.sin());
		let lift = 0.48 + 0.33 * (i % 3) as f32;
		// The blade's local +X bends down as the leaf extends outward.
		let path = d * (2.23 + 0.32 * a.sin()) + Vec3::Y * lift;
		let tilt = Quat::from_rotation_y(-a)
			* Quat::from_rotation_z(-FRAC_PI_2 + lift.atan2(path.x.hypot(path.z)));
		q.blade(
			top + path * 0.5,
			vec3(0.39, path.length() * 0.5, 0.36),
			tilt,
			if i % 2 == 0 { 0x4e9742 } else { 0x17674d },
		);
	}
	for i in 0..4 {
		let a = i as f32 * 1.57;
		q.ball(top + vec3(a.cos() * 0.19, -0.15, a.sin() * 0.19), vec3(0.16, 0.22, 0.16), 0xa3a133);
	}
}

// An old solar instrument remounted above the municipal observatory.
fn astrolabe(q: &mut Quarter, at: Vec3, r: f32) {
	let face = Quat::from_rotation_x(FRAC_PI_2);
	q.torus(at, r, r * 0.069, face, BRASS);
	q.torus(at, r * 0.85, r * 0.027, face, glow(0xffc861));
	q.torus(at, r * 0.93, r * 0.044, Quat::from_rotation_z(0.51), LIME);
	q.torus(
		at,
		r * 0.7,
		r * 0.044,
		Quat::from_rotation_z(-0.77) * Quat::from_rotation_x(0.71),
		BRASS,
	);
	q.ball(at, Vec3::splat(0.32 * r), glow(0xffc041));
	for i in 0..12 {
		let a = i as f32 * TAU / 12.;
		let mark = vec3(a.cos(), a.sin(), 0.);
		q.beam(
			at + mark * (r * 0.85),
			at + mark * r * (if i % 3 == 0 { 1.22 } else { 1.04 }),
			r * 0.05,
			LIME,
		);
	}
}

fn crown(q: &mut Quarter) {
	// Tapered drums and a stepped, fluted base. The mullions bow outwards
	// to meet the observation deck, then continue into free-standing horns.
	for (y, h, r, top) in [
		(0., 7., 10.1, 8.9),
		(7., 15., 8.25, 5.6),
		(22., 9., 5.6, 7.9),
		(31., 4.5, 7.6, 4.6),
		(35.5, 4.5, 4.3, 2.),
	] {
		q.cone(Vec3::Y * (y + 0.5 * h), r, top, h, SHADE);
		q.torus(Vec3::Y * (y + h), top + 0.39, 0.49, Quat::IDENTITY, LIME);
		q.torus(Vec3::Y * (y + h - 0.62), top + 0.29, 0.16, Quat::IDENTITY, BRASS);
		for j in 1..=(h / 2.6) as usize {
			let t = j as f32 * 2.6 / h;
			q.cylinder(Vec3::Y * (y + t * h), r + (top - r) * t + 0.11, 0.56, OCEAN);
		}
		for j in 0..22 {
			let a = j as f32 * TAU / 22.;
			let axis = vec3(a.cos(), 0., a.sin());
			q.beam(
				axis * (r + 0.11) + Vec3::Y * y,
				axis * (top + 0.11) + Vec3::Y * (y + h),
				0.44,
				if j % 5 == 0 { BRASS } else { LIME },
			);
		}
	}
	q.ball(Vec3::Y * 31., vec3(10.7, 1.2, 10.7), LIME);
	q.torus(Vec3::Y * 31., 10.67, 0.22, Quat::IDENTITY, glow(0x54fbeb));
	for side in [-1., 1.] {
		for j in 0..3 {
			let z = (j as f32 - 1.) * 2.35;
			let foot = vec3(side * 6., 24., z);
			let tip = vec3(side * (10. + j as f32 * 0.76), 39. + j as f32 * 2.1, z);
			let dir = tip - foot;
			let turn = Quat::from_rotation_arc(Vec3::Y, dir.normalize())
				* Quat::from_rotation_y(if side > 0. { PI } else { 0. });
			q.blade((foot + tip) * 0.5, vec3(1.47, dir.length() * 0.5, 1.05), turn, LIME);
			q.ball(tip + turn * Vec3::X * (1.47 * 1.92), Vec3::splat(0.45), BRASS);
		}
		q.cone(vec3(side * 4., 2.4, 10.), 0.56, 0.21, 4.8, LIME);
	}
	q.arc_sail(vec3(-5., 5.15, 9.24), vec3(5., 5.15, 9.24), 4.2, 1.48, cloth(GUAVA));
	q.cone(Vec3::Y * 40., 2.12, 0.39, 3.1, BRASS);
	astrolabe(q, Vec3::Y * 46.4, 5.7);
}

// Each tier turns its planted balcony towards the light. Offset the floor
// plates around a continuous core to form opposing swept profiles.
fn heliotrope(q: &mut Quarter, floors: usize, tint: u32, side: f32) {
	let height = floors as f32 * STOREY;
	q.cone(Vec3::Y * (height * 0.5), 5., 3.5, height, SHADE);
	for i in 0..floors {
		let t = i as f32 / floors as f32;
		let a = t * PI * 1.56 * side;
		let r = 7.35 - 1.42 * t + 0.71 * (t * TAU).sin();
		let p = vec3(1.58 * a.sin(), i as f32 * STOREY, 0.89 * a.cos());
		let tier = p + Vec3::Y * STOREY;
		q.cone(p + Vec3::Y * STOREY * 0.5, r - 0.3, r, STOREY, SHADE);
		q.ball(tier, vec3(r + 1.63, 0.54, r + 1.63), LIME);
		q.torus(tier, r + 1.57, 0.19, Quat::IDENTITY, tint);
		q.torus(tier - Vec3::Y * 0.69, r + 0.13, 0.11, Quat::IDENTITY, BRASS);
		for j in 0..18 {
			let phi = a + j as f32 * TAU / 18.;
			let dir = vec3(phi.cos(), 0., phi.sin());
			let tangent = vec3(-dir.z, 0., dir.x);
			q.beam(
				p + dir * (r - 0.27) - tangent * side * 0.44,
				tier + dir * (r + 0.25) + tangent * side * 0.44,
				0.25,
				LIME,
			);
			if j % 6 < 3 {
				let shrub = tier + dir * (r + 0.8) + Vec3::Y * 0.55;
				q.rock(
					shrub,
					vec3(0.67, 0.58, 1.42),
					Quat::from_rotation_y(-phi),
					if j % 2 == 0 { FERN } else { 0x71a034 },
				);
			}
		}
	}
	q.ball(Vec3::Y * height, vec3(4.9, 2.48, 4.9), tint);
	q.cone(Vec3::Y * (height + 3.79), 0.33, 0.07, 4.7, BRASS);
	q.ball(Vec3::Y * (height + 6.13), Vec3::splat(0.39), glow(0xffcd68));
}

// Floor plates project beyond the glazing and carry the continuous sun screens.
// Occupied units have open windows, a recessed stair and a real gallery cut.
fn terrace(q: &mut Quarter, floors: usize, accent: u32, inhabited: bool) {
	let home = accent == GUAVA || accent == LAGOON;
	let edge = if home { 0xf5b773 } else { 0x97d4cb };
	let podium = |q: &mut Quarter| {
		for x in [-10., -5., 0., 5., 10.] {
			for z in [-5.7, 5.7] {
				q.cylinder(vec3(x, 1.85, z), 0.24, 3.7, LIME);
				q.cylinder(vec3(x, 0.17, z), 0.32, 0.34, TEAK);
			}
		}
		for i in 0..3 {
			let x = -3.65 + i as f32 * 5.2;
			let dye = [accent, PAPAYA, LAGOON][i];
			q.block(vec3(x, 1.83, -0.65), vec3(5.1, 3.66, 8.6), SHADE);
			q.block(vec3(x, 2.87, 3.87), vec3(5., 0.66, 0.46), dye);
			q.rot(vec3(x, 2.46, 4.62), vec3(5., 0.12, 1.62), Quat::from_rotation_x(0.2), dye);
			for k in -2..=2 {
				q.rot(
					vec3(x + k as f32, 2.54, 4.62),
					vec3(0.23, 0.06, 1.62),
					Quat::from_rotation_x(0.2),
					CHALK,
				);
			}
			for dx in [-2.28, 0.7, 2.28] {
				q.block(vec3(x + dx, 1.3, 3.7), vec3(0.12, 2.6, 0.2), TEAK);
			}
			q.block(vec3(x - 0.8, 0.42, 4.05), vec3(2.85, 0.84, 0.7), wood(TEAK));
			q.block(vec3(x - 0.8, 0.88, 4.05), vec3(3., 0.1, 0.8), LIME);
			for k in 0..5 {
				q.ball(
					vec3(x - 1.9 + k as f32 * 0.53, 1.04, 4.05),
					vec3(0.19, 0.15, 0.19),
					[GUAVA, BRASS, FERN][(k + i) % 3],
				);
			}
		}
		for side in [-1., 1.] {
			q.block(vec3(10.3 * side, 3.15, 0.), vec3(2.1, 0.3, 12.), accent);
			for z in [-3., 0., 3.] {
				q.cylinder(vec3(10.36 * side, 1.5, z), 0.14, 3., TEAK);
			}
		}
		if inhabited {
			// 21 risers, open at both landings. The storefront stops short of this run.
			for k in 0..21 {
				let h = STOREY * (k + 1) as f32 / 21.;
				q.block(vec3(-8., h * 0.5, 3. - 0.3 * k as f32), vec3(1.95, h, 0.301), stone(LIME));
			}
			for x in [-8.93, -7.07] {
				q.beam(vec3(x, 0.97, 3.), vec3(x, 4.73, -3.), 0.075, TEAK);
				for k in 0..=5 {
					q.block(
						vec3(x, 0.54 + 0.74 * k as f32, 3. - 1.2 * k as f32),
						vec3(0.06, 1., 0.06),
						INK,
					);
				}
			}
		}
	};
	podium(q);
	for i in 1..=floors {
		let y = i as f32 * STOREY;
		let open = inhabited && i == 1;
		let narrow = if i >= floors.saturating_sub(1) && floors > 4 { 1.55 } else { 0. };
		let w = 21. - 2. * narrow;
		let d = 11.6 - narrow;
		if open {
			for (x, z, dx, dz) in [
				(-10.25, 0., 2.5, 13.8),
				(2.25, 0., 18.5, 13.8),
				(-8., -5.025, 2., 3.75),
				(-8., 5.025, 2., 3.75),
			] {
				q.block(vec3(x, y - 0.15, z), vec3(dx, 0.3, dz), stone(LIME));
			}
		} else {
			q.block(vec3(0., y - 0.15, 0.), vec3(w + 2., 0.3, d + 2.2), LIME);
		}
		if i == floors {
			break;
		}
		if !open {
			q.block(
				vec3(0., y + 1.75, 0.),
				vec3(w - 0.2, 3.5, d - 0.2),
				if i % 3 == 1 { 0x286173 } else { SHADE },
			);
		}
		for (center, yaw, span) in [
			(vec3(0., y, d * 0.5), 0., w),
			(vec3(0., y, -d * 0.5), PI, w),
			(vec3(w * 0.5, y, 0.), FRAC_PI_2, d),
			(vec3(-w * 0.5, y, 0.), -FRAC_PI_2, d),
		] {
			q.section(center, yaw, |q| {
				let bays = if span > 14. { 7 } else { 4 };
				q.block(vec3(0., 0.43, 0.), vec3(span, 0.86, 0.22), if home { LIME } else { edge });
				q.block(vec3(0., 3.14, 0.), vec3(span, 0.72, 0.22), LIME);
				for k in 0..=bays {
					let x = span * (k as f32 / bays as f32 - 0.5);
					q.block(
						vec3(x, 1.75, 0.),
						vec3(0.16, 3.5, 0.28),
						if home { TEAK } else { INK },
					);
					if !open && k < bays && (k + i) % 5 == 1 {
						q.block(
							vec3(x + span / (2. * bays as f32), 1.82, 0.),
							vec3(span / bays as f32 - 0.19, 1.91, 0.11),
							if (k + i) % 2 == 0 { 0xb7d4c1 } else { 0xeeac63 },
						);
					}
				}
				q.ball(vec3(0., 2.81, 0.42), vec3(span * 0.5 + 0.79, 0.15, 1.21), accent);
				if inhabited && i > 1 {
					let offset = 0.76 * (1.5 * i as f32).sin();
					let width = span * 0.39;
					q.ball(vec3(offset, 0.13, 0.87), vec3(width, 0.34, 1.75), CHALK);
					q.ball(vec3(offset, 0.27, 0.87), vec3(width * 0.97, 0.26, 1.73), accent);
					for k in -4..=4 {
						let t = k as f32 / 5.;
						let shrub = vec3(offset + t * width, 0.67, 1.9 - 0.85 * t * t);
						q.rock(
							shrub,
							vec3(width * 0.144, 0.34 + 0.22 * (3. * t).cos(), 0.46),
							Quat::from_rotation_y(0.43 * t),
							if k % 2 == 0 { FERN } else { 0x75ad47 },
						);
					}
				}
				if home || open {
					q.block(vec3(0., 0.37, 0.88), vec3(span + 1.86, 0.66, 0.16), CHALK);
					q.block(vec3(0., 0.99, 0.88), vec3(span + 1.86, 0.09, 0.1), accent);
					for k in 0..=bays {
						let x = (span + 1.7) * (k as f32 / bays as f32 - 0.5);
						q.block(vec3(x, 0.82, 0.88), vec3(0.065, 0.31, 0.065), INK);
					}
				} else {
					for k in 0..=bays {
						let x = span * (k as f32 / bays as f32 - 0.5);
						q.block(vec3(x, 1.75, 0.44), vec3(0.27, 3.5, 0.96), LIME);
					}
				}
				if span > 14. {
					let x = if i % 2 == 0 && home { -4.5 } else { 4.5 };
					q.block(vec3(x, 0.45, 0.56), vec3(3.4, 0.5, 0.64), accent);
					for k in -3..=3 {
						q.ball(
							vec3(x + 0.46 * k as f32, 0.91, 0.57),
							vec3(0.37, 0.26 + 0.08 * (k % 2) as f32, 0.35),
							if k % 2 == 0 { FERN } else { 0x729541 },
						);
					}
				}
			});
		}
	}
	let roof = floors as f32 * STOREY;
	q.block(vec3(-4., roof + 1.25, 0.), vec3(5., 2.5, 5.3), accent);
	q.block(vec3(-4., roof + 2.55, 0.), vec3(6., 0.24, 6.1), LIME);
	for k in 0..6 {
		q.block(vec3(-6. + k as f32 * 0.8, roof + 1.3, 2.72), vec3(0.26, 2.45, 0.25), LIME);
	}
	if !inhabited && floors >= 5 && !home {
		// Lift towers carry the vertical rhythm above the cantilevered decks.
		let y = roof * 0.5;
		q.block(vec3(-6.7, y + 0.925, 5.37), vec3(3.95, roof + 1.85, 2.68), accent);
		for i in -2..=2 {
			q.block(vec3(-6.7 + 0.83 * i as f32, y + 1., 6.79), vec3(0.29, roof + 1.8, 0.35), LIME);
		}
		q.block(vec3(-6.7, roof + 1.91, 5.37), vec3(4.3, 0.2, 2.99), LIME);
	}
	if floors >= 4 {
		for (x, z) in [(2., -3.), (7., -3.), (2., 3.), (7., 3.)] {
			q.block(vec3(x, roof + 1.26, z), vec3(0.19, 2.52, 0.19), TEAK);
		}
		for k in 0..if inhabited { 2 } else { 11 } {
			q.block(
				vec3(1.5 + k as f32 * (if inhabited { 6. } else { 0.6 }), roof + 2.6, 0.),
				vec3(0.25, 0.18, 6.9),
				LIME,
			);
		}
		q.cylinder(vec3(4.5, roof + 0.21, 0.), 1.7, 0.42, accent);
		q.rock(vec3(4.5, roof + 0.65, 0.), vec3(1.4, 0.63, 1.4), Quat::IDENTITY, FERN);
		if inhabited {
			for sign in [-1., 1.] {
				let p = vec3(-5. + sign * 3., roof, -2.);
				q.cylinder(p + Vec3::Y * 0.25, 1., 0.5, LIME);
				palm(q, p + Vec3::Y * 0.43, 4.8 + sign * 0.73);
			}
			for j in -1..=1 {
				let z = j as f32 * 2.3;
				q.arc_sail(
					vec3(1.6, roof + 2.76, z),
					vec3(7.48, roof + 2.76, z),
					2.18,
					0.78,
					cloth(if j == 0 { accent } else { LIME }),
				);
			}
		}
	}
}

// The two occupied bays share a structural grid, hardwood floor and library.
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
		let w = n as f32 + 0.23;
		for side in [-1., 1.] {
			for edge in [-1., 1.] {
				q.cone(
					vec3(side * (w * 0.5 - 0.13), 0.12, 0.4 * edge),
					0.045,
					0.065,
					0.24,
					wood(TEAK),
				);
			}
			q.block(vec3(side * w * 0.5, 0.47, 0.), vec3(0.17, 0.52, 1.13), accent);
		}
		q.block(vec3(0., 0.26, 0.), vec3(w, 0.14, 1.04), wood(0x723723));
		for i in 0..n {
			let x = i as f32 - (n - 1) as f32 * 0.5;
			q.block(vec3(x, 0.43, 0.07), vec3(0.97, 0.23, 0.98), accent);
			q.rot(
				vec3(x, 0.72, -0.37),
				vec3(0.97, 0.78, 0.26),
				Quat::from_rotation_x(-0.16),
				accent,
			);
			if i % 2 == 0 {
				q.rot(
					vec3(x + 0.09, 0.84, -0.09),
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
	q.block(vec3(8.38, 0.99, 3.86), vec3(3.55, 0.1, 0.91), stone(CHALK));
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
	q.block(vec3(0., 0.76, 0.), vec3(w, 0.09, d), wood(0xc28348));
	for side in [-1., 1.] {
		let x = side * (w * 0.5 - 0.15);
		for z in [-d * 0.38, d * 0.38] {
			q.block(vec3(x, 0.36, z), vec3(0.065, 0.72, 0.065), INK);
		}
		q.block(vec3(x, 0.1, 0.), vec3(0.065, 0.065, d * 0.8), INK);
	}
}

fn swivel(q: &mut Quarter, p: Vec3, yaw: f32) {
	q.section(p, yaw, |q| {
		q.cylinder(Vec3::Y * 0.26, 0.047, 0.42, INK);
		for i in 0..5 {
			let a = i as f32 * TAU / 5.;
			let foot = vec3(0.29 * a.cos(), 0.055, 0.29 * a.sin());
			q.beam(Vec3::Y * 0.13, foot, 0.042, INK);
			q.ball(foot, Vec3::splat(0.055), INK);
		}
		q.block(vec3(0., 0.49, 0.), vec3(0.59, 0.124, 0.52), cloth(0xd97232));
		q.block(vec3(0., 0.69, -0.29), vec3(0.08, 0.43, 0.067), INK);
		q.rot(
			vec3(0., 0.87, -0.27),
			vec3(0.57, 0.49, 0.12),
			Quat::from_rotation_x(-0.14),
			cloth(0xb74724),
		);
	});
}

fn fountain(q: &mut Quarter) {
	q.cylinder(-Vec3::Y * 0.09, 4.18, 0.22, stone(0xe8c597));
	q.cylinder(Vec3::Y * 0.23, 3.23, 0.44, LIME);
	q.cylinder(Vec3::Y * 0.47, 2.96, 0.06, tile(0x3dbbb8));
	for i in 0..28 {
		let a = i as f32 * TAU / 28.;
		q.rot(
			vec3(3.06 * a.cos(), 0.51, 3.06 * a.sin()),
			vec3(0.24, 0.15, 0.65),
			Quat::from_rotation_y(-a),
			if i % 2 == 0 { OCEAN } else { LIME },
		);
	}
	for level in 0..2 {
		let y = 0.51 + level as f32 * 1.24;
		let r = 1.56 - level as f32 * 0.62;
		q.cone(Vec3::Y * (y + 0.41), 0.55, 0.22, 0.82, stone(LIME));
		q.cone(Vec3::Y * (y + 1.), 0.22, r, 0.41, stone(0xf8d58e));
		q.cylinder(Vec3::Y * (y + 1.22), r, 0.053, LAGOON);
		for i in 0..10 {
			let a = i as f32 * TAU / 10.;
			q.cylinder(vec3(r * a.cos(), y + 0.6, r * a.sin()), 0.029, 1.2, 0x71d1d1);
		}
	}
	astrolabe(q, Vec3::Y * 3.71, 0.81);
}

fn runabout(q: &mut Quarter, tint: u32) {
	q.ball(vec3(0., 0.64, 0.), vec3(0.98, 0.47, 2.23), tint);
	q.ball(vec3(0., 0.99, -0.22), vec3(0.81, 0.56, 1.46), SHADE);
	q.ball(vec3(0., 1.43, -0.41), vec3(0.63, 0.17, 0.92), CHALK);
	for side in [-1., 1.] {
		q.beam(vec3(side * 0.78, 0.83, 0.7), vec3(side * 0.55, 1.44, 0.16), 0.067, CHALK);
		q.ball(vec3(side * 0.75, 0.66, 0.), vec3(0.29, 0.31, 1.91), tint);
		q.ball(vec3(side * 0.72, 0.74, 1.88), vec3(0.17, 0.14, 0.092), glow(0xffe8ab));
		q.ball(vec3(side * 0.73, 0.71, -1.88), vec3(0.17, 0.09, 0.075), glow(0xe84028));
		for z in [-1.25, 1.24] {
			let hub = vec3(side * 0.889, 0.32, z);
			q.torus(hub, 0.228, 0.093, Quat::from_rotation_z(FRAC_PI_2), INK);
			q.ball(hub, vec3(0.107, 0.164, 0.164), LIME);
		}
	}
}

fn skimmer(q: &mut Quarter, tint: u32) {
	let bank = if tint == GUAVA { 0.31 } else { -0.24 };
	let roll = Quat::from_rotation_z(bank);
	q.ball(Vec3::ZERO, vec3(0.72, 0.54, 2.33), LIME);
	q.ball(roll * vec3(0., 0.39, 0.33), vec3(0.53, 0.43, 1.17), tile(SHADE));
	q.ball(roll * vec3(0., 0.48, -0.61), vec3(0.31, 0.26, 0.83), tint);
	for side in [-1., 1.] {
		let swept = roll * Quat::from_rotation_y(0.62 * side);
		let wing = roll * vec3(1.35 * side, 0., -0.52);
		q.rot(wing, vec3(3.59, 0.134, 1.05), swept, tint);
		q.rot(wing + Vec3::Z * 0.54, vec3(3.56, 0.115, 0.18), swept, CHALK);
		let pod = roll * vec3(1.93 * side, 0., -0.86);
		q.ball(pod, vec3(0.35, 0.34, 1.47), SHADE);
		for dz in [-1.09, -0.8, 0.5] {
			q.torus(
				pod + Vec3::Z * dz,
				0.33,
				0.074,
				Quat::from_rotation_x(FRAC_PI_2),
				if dz < 0. { glow(0x6cfff9) } else { BRASS },
			);
		}
		let fin = pod + roll * vec3(0.18 * side, 0.52, -0.58);
		q.rot(
			fin,
			vec3(0.13, 1.24, 0.69),
			roll * Quat::from_rotation_z(-0.37 * side) * Quat::from_rotation_x(-0.43),
			tint,
		);
		q.ball(pod - Vec3::Z * 1.49, vec3(0.14, 0.14, 0.53), glow(0x75f5ff));
	}
}
