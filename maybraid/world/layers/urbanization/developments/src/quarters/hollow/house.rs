use super::*;

pub(super) fn build(q: &mut Quarter, h: Home, k: SeededHash, trade: u32, market: &OldCityMarket) {
	let (a, b, s) = (h.a, h.b, h.side);
	let i = (k.unit(623) * 4.99) as usize;
	let wall = [0xc37b4e, 0xead7b4, 0xd6965c, 0xb85b3b, 0xe2ceac][i];
	let skin = [glaze(0x275d65), glaze(0x893638), glaze(0x35425a), glaze(0x346b62)][trade as usize];
	let roof = FLOOR + 2.83 + k.unit(192) * 1.15;
	// Both display wings have continuous footings from the slope planner.
	q.block(v(0., 0.017, 0.), v(2. * a, 0.034, 2. * b), Finish::Pavers.tint(0xb38762));
	for hand in [-1., 1.] {
		let x = (a - 0.07) * hand;
		q.block(v(x, 1.44, 0.), v(0.14, FLOOR, 2. * b), wall);
		q.block(v((a + 1.06) * 0.5 * hand, 1.42, -b), v(a - 1.06, 2.84, 0.17), basalt(0x785448));
		q.block(v(1.08 * hand, 1.22, -b - 0.095), v(0.16, 2.44, 0.22), JADE);
		q.block(v(1.17 * hand, 1.21, -b - 0.22), v(0.066, 2.42, 0.068), GOLD);
		let bay = (a + 1.22) * hand * 0.5;
		q.block(v(bay, 0.49, -b - 0.24), v(a - 1.26, 0.98, 0.53), Finish::Ashlar.tint(0xb48764));
		q.block(v(bay, 1., -b - 0.29), v(a - 1.18, 0.11, 0.62), DARK);
		q.block(v(bay, 1.74, -b - 0.105), v(a - 1.34, 1.29, 0.12), Finish::Window.tint(0x1d363e));
		q.block(v(bay, 2.32, -b - 0.29), v(a - 1.41, 0.028, 0.10), AMBER);
		q.block(v(bay, 2.55, -b - 0.26), v(a - 1.11, 0.28, 0.51), skin);
		q.group(Detail::Facade, |q| {
			for j in -1..=1 {
				q.block(
					v(bay + j as f32 * (a - 1.36) * 0.27, 1.75, -b - 0.19),
					v(0.043, 1.26, 0.07),
					GOLD,
				);
			}
			// Folded awnings over the display bays, clear of the paired landing.
			let dye = [0x196760, 0xa33726, 0x243d5b, 0x883349][trade as usize];
			// A neighbouring stair can come up under the outside pendant
			// on a hairpin. Retract the entire shade on that side.
			let corner = h.world((a - 0.19) * hand * s, 0., -b - 1.26).xz();
			let tight = h.bridge.is_some()
				|| market.corridors().any(|r| lanes::distance(corner, r.path[0], r.path[5]) < 0.85);
			let reach = if tight { 0.89 } else { 1.26 };
			let tip = v(bay, 2.46, -b - reach);
			q.arc_sail(v(bay, 2.74, -b - 0.05), tip, a - 1.08, 0.14, Finish::Brocade.tint(dye));
			q.block(tip, v(a - 1.05, 0.057, 0.061), GOLD);
			for i in -1..=1 {
				let length = if i == 0 { 0.34 } else { 0.19 };
				let x = i as f32 * (a - 1.1) / 3.;
				q.block(
					tip + v(x, -length * 0.5, 0.),
					v((a - 1.12) / 3., length, 0.042),
					cloth(dye),
				);
				q.block(tip + v(x, -length, -0.01), v((a - 1.12) / 3., 0.037, 0.05), GOLD);
			}
			let pin = v((a - 0.19) * hand, 2.79, -b);
			q.beam(pin, pin + v(0., 0.16, -reach), 0.097, DARK);
			let tip = pin + v(0., 0.16, -reach);
			q.beam(tip, tip - Vec3::Y * 0.67, 0.034, GOLD);
			q.instance(
				Form::Shard,
				tip - Vec3::Y * 0.77,
				v(0.12, 0.39, 0.13),
				Quat::IDENTITY,
				AMBER,
			);
		});
		// Window sills and the solid rear piers frame a screened sleeping bay.
		q.block(v(x, FLOOR + 0.48, 0.), v(0.15, 0.96, 2. * b), wall);
		q.block(v(x, (FLOOR + 2.14 + roof) * 0.5, 0.), v(0.15, roof - FLOOR - 2.14, 2. * b), wall);
		for z in [-b + 0.27, 0., b - 0.54] {
			q.block(v(x, FLOOR + 1.55, z), v(0.15, 1.24, if z > 0. { 1.08 } else { 0.54 }), wall);
		}
		q.block(v(x, FLOOR + 0.97, 0.), v(0.29, 0.09, 2. * b), skin);
		q.block(
			v((a + 0.91) * hand * 0.5, (FLOOR + roof) * 0.5, -b),
			v(a - 0.91, roof - FLOOR, 0.21),
			wall,
		);
		q.block(v(hand * 0.93, FLOOR + 1.16, -b - 0.105), v(0.14, 2.32, 0.19), DARK);
		for offset in [0.13, 0.35] {
			q.block(
				v(hand * (a - offset), 0.5 * (FLOOR + roof), -b - 0.13),
				v(0.10, roof - FLOOR, 0.15),
				skin,
			);
		}
	}
	q.block(v(0., 2.58, -b), v(2.24, 0.57, 0.22), DARK);
	q.block(v(0., 2.30, -b - 0.07), v(1.84, 0.042, 0.12), AMBER);
	q.block(v(0., (roof + FLOOR + 2.19) * 0.5, -b), v(1.91, roof - FLOOR - 2.19, 0.25), wall);
	if h.bridge.is_some() {
		// The crossing needs full standing clearance up to its jambs.
		q.block(v(0., FLOOR + 2.22, -b - 0.09), v(2.04, 0.15, 0.34), skin);
	} else {
		q.arc(v(0., FLOOR + 1.68, -b - 0.16), v(1.05, 0.68, 0.16), Quat::IDENTITY, 180, 84, skin);
		q.block(v(0., FLOOR + 1.97, -b), v(1.78, 0.61, 0.064), Finish::Window.tint(0x213443));
		for y in [0.52, 0.97] {
			q.block(
				v(0., FLOOR + y, -b - 0.04),
				v(1.83, if y < 0.6 { 0.86 } else { 0.1 }, 0.22),
				if y < 0.6 { skin } else { GOLD },
			);
		}
	}
	// Offset rear door aligns with the work aisle regardless of stair hand.
	let gap = if h.court > 0. { 0.63 } else { 0. };
	for side in [-1., 1.] {
		let edge = -0.67 * s + side * gap;
		q.block(
			v((edge + side * a) * 0.5, 1.19, b - 0.06),
			v((side * a - edge).abs(), 2.38, 0.12),
			wall,
		);
	}
	q.block(v(0., (roof + 2.36) * 0.5, b - 0.06), v(2. * a, roof - 2.36, 0.13), wall);
	stair(q, h, FLOOR, true);
	if h.court > 0. {
		court(q, h, skin);
	}
	roofline(q, h, k, roof, skin, wall);
}

pub(super) fn stair(q: &mut Quarter, h: Home, height: f32, top: bool) {
	let (rail, cap) =
		if h.style.is_some() { (wood(0x72452f), wood(0xbb7a45)) } else { (JADE, GOLD) };
	let (a, b, s) = (h.a, h.b, h.side);
	let inner = a - 2.06;
	// The street wall consumes part of the landing. Leave space for
	// the 0.8 m player capsule to turn between the wall and stair divider.
	let landing = if h.loft_count.is_some() { 1.42 } else { 0.85 };
	let half = landing * 0.5;
	let z = b - landing;
	q.block(v(-1.03 * s, height - 0.109, 0.), v(2. * a - 2.06, 0.218, 2. * b), WOOD);
	q.block(v(s * (a - 1.03), height - 0.109, -b + half), v(2.06, 0.218, landing), WOOD);
	q.block(v(s * (a - 1.03), height * 0.5 - 0.106, b - half), v(2.06, 0.212, landing), DARK);
	q.block(
		v(s * inner, height * 0.5, half),
		v(0.09, height, 2. * b - landing),
		Finish::Cast.tint(0xc58e6a),
	);
	if top {
		q.block(v(s * inner, height + 0.45, half), v(0.084, 0.9, 2. * b - landing), rail);
		q.block(v(s * inner, height + 0.94, half), v(0.13, 0.08, 2. * b - landing), cap);
	}
	let run = 2. * z / 7.;
	q.group(Detail::Circulation, |q| {
		for i in 0..7 {
			let at = -z + (i as f32 + 0.5) * run;
			for (x, rise) in [(a - 0.595, i + 1), (a - 1.56, 15 - i)] {
				q.block(
					v(x * s, height * rise as f32 / 16. - 0.098, at),
					v(0.97, 0.196, run + 0.004),
					if i == 3 && h.style.is_none() { GOLD } else { WOOD },
				);
			}
		}
		for y in [0.42, 0.97] {
			let z = if h.style.is_some() { z - 0.12 } else { z };
			q.beam(v((a - 1.08) * s, y, -z), v((a - 1.08) * s, y + height * 0.5, z), 0.064, DARK);
		}
		if top {
			q.block(v((a - 0.595) * s, height + 0.47, -z), v(0.96, 0.94, 0.075), DARK);
		}
	});
}

pub(super) fn court(q: &mut Quarter, h: Home, skin: u32) {
	let (s, l) = (h.side, h.court);
	q.section(v(-0.67 * s, 0., h.b), 0., |q| {
		q.block(v(0., -0.12, l * 0.5), v(2.48, 0.24, l), flagstone(0xb68862));
		for hand in [-1., 1.] {
			q.block(v(hand * 1.15, -1.92, l - 0.2), v(0.17, 3.84, 0.24), DARK);
			q.block(v(hand * 1.15, 0.44, l * 0.5), v(0.13, 0.88, l), skin);
			q.block(v(hand * 1.15, 0.91, l * 0.5), v(0.16, 0.074, l), GOLD);
		}
		if h.alley.is_none() {
			q.block(v(0., 0.49, l - 0.16), v(2.27, 0.98, 0.32), DARK);
			for j in -3..=3 {
				q.blade(
					v(j as f32 * 0.27, 1.18, l - 0.16),
					v(0.35, 0.77, 0.26),
					Quat::from_rotation_z(j as f32 * 0.39),
					matte(0x438470),
				);
			}
		}
		if l >= 3. {
			for sign in [-1., 1.] {
				for z in [0.14, 1.89] {
					q.block(v(sign * 1.16, 1.36, z), v(0.17, 2.72, 0.24), LIME);
				}
				q.block(v(sign * 1.16, 2.37, 1.), v(0.16, 0.41, 2.), DARK);
				for z in [0.59, 1., 1.41] {
					q.block(v(sign * 1.16, 1.55, z), v(0.051, 1.22, 0.052), GOLD);
				}
				q.block(v(sign * 1.16, 1.36, l - 0.22), v(0.12, 2.72, 0.13), INK);
			}
			q.block(v(0., 2.66, 1.), v(2.55, 0.21, 2.), WOOD);
			q.arc_sail(v(0., 2.71, 1.9), v(0., 2.71, l - 0.19), 2.41, 0.25, SILK);
		}
	});
}

fn roofline(q: &mut Quarter, h: Home, k: SeededHash, y: f32, skin: u32, wall: u32) {
	let (a, b, s) = (h.a, h.b, h.side);
	// Broad lacquered eaves fold up into a wind scoop. The form varies
	// independently of the trade downstairs.
	q.block(v(0., y, 0.), v(2. * a + 0.32, 0.21, 2. * b + 0.31), DARK);
	q.block(v(0., y + 0.14, 0.), v(2. * a + 0.38, 0.12, 2. * b + 0.35), GOLD);
	q.block(v(0., y + 0.27, 0.), v(2. * a + 0.29, 0.20, 2. * b + 0.28), skin);
	let peak = 1.3 + k.unit(276) * 2.23;
	if k.unit(533) < 0.50 {
		let c = v(s * 0.37, y + 0.37, 0.);
		q.arc(c, v(a - 0.44, peak, b * 2.), Quat::IDENTITY, 180, 91, skin);
		for z in [-b, b] {
			q.arc(
				c + Vec3::Z * z,
				v(a - 0.48, peak - 0.07, 0.15),
				Quat::IDENTITY,
				180,
				2,
				Finish::Window.tint(0x173447),
			);
			q.arc(c + Vec3::Z * z, v(a - 0.36, peak + 0.05, 0.21), Quat::IDENTITY, 180, 95, GOLD);
			for i in -3..=3 {
				let x = i as f32 / 4.;
				let h = peak * (1. - x * x).sqrt();
				q.block(
					c + v(x * (a - 0.48), h * 0.5, z.signum() * (b + 0.11)),
					v(0.072, h, 0.092),
					JADE,
				);
			}
		}
	} else {
		let high = peak + 0.55;
		q.batter(v(s * (a - 0.94), y + high * 0.5, 0.48), v(1.74, high, b + 0.74), 0.71, wall);
		q.block(v(s * (a - 0.94), y + high, 0.48), v(1.41, 0.23, b), skin);
		q.block(v(s * (a - 0.94), y + high - 0.38, 0.48 - b * 0.40), v(1.13, 0.52, 0.16), INK);
		for i in -1..=1 {
			q.block(
				v(s * (a - 0.94), y + high - 0.36 + 0.16 * i as f32, 0.34 - b * 0.4),
				v(1.24, 0.043, 0.26),
				GOLD,
			);
		}
		for j in 0..3 {
			let x = -s * (a - 0.49 - j as f32 * (2. * a - 1.92) / 3.);
			let t = high * (0.42 + j as f32 * 0.14);
			q.beam(v(x, y + 0.3, -b + 0.21), v(x, y + t, -b + 0.21), 0.083, DARK);
			q.arc_sail(
				v(x, y + t, -b + 0.21),
				v(x, y + 0.51, b - 0.2),
				(2. * a - 1.94) / 3.,
				t * 0.24,
				if j == 1 { SILK } else { Finish::Brocade.tint(0xb94427) },
			);
		}
	}
	for sign in [-1., 1.] {
		let x = sign * (a - 0.27);
		let e = v(x, y - 0.18, -b - 0.84);
		q.beam(e, v(x, y - 0.67, -b), 0.09, INK);
		q.beam(e, v(x, y - 0.18, -b), 0.12, GOLD);
		if sign == s {
			for i in 0..3 {
				let l = 1.48 + 0.61 * i as f32;
				let p = e - Vec3::X * (i as f32 * 0.23 * s);
				q.instance(
					Form::Sail(0),
					p - Vec3::Y * l * 0.5,
					v(0.22, 0.25, l),
					Quat::from_rotation_x(FRAC_PI_2),
					if i == 1 { SILK } else { skin },
				);
				q.block(p - Vec3::Y * l, v(0.23, 0.081, 0.12), GOLD);
			}
		}
	}
	q.block(v(0., y - 0.19, -b - 0.46), v(2. * a, 0.081, 0.93), skin);
}
