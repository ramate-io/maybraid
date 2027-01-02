//! Reuse the hillside homes, stairs, fittings and room selection on a shared
//! landing or on paired terraces with a turning passage.
use super::*;
use houses::Style;

pub(in crate::quarters) fn build(q: &mut Quarter, kind: Housing, seed: u32, distant: bool) {
	let mut homes = Vec::new();
	let hash = SeededHash::new(seed);
	for (row, z) in [-22., -9., 9., 22.].into_iter().enumerate() {
		let inner = row == 1 || row == 2;
		// The shallow arcade keeps the two facing rows and the market passage.
		if kind == Housing::Arcade && !inner {
			continue;
		}
		let yaw = if row == 0 || row == 2 { 0. } else { PI };
		for (col, x) in [-18., -8., 8., 18.].into_iter().enumerate() {
			let id = (row * 4 + col) as u32;
			// One corner may open onto a planted court.
			if kind != Housing::Arcade
				&& inner && (col == 0 || col == 3)
				&& hash.unit(520 + id) < 0.35
			{
				q.trees.push(v(x, 0., z));
				continue;
			}
			let style = match (kind, hash.unit(72 + id)) {
				(Housing::RentalCourt, t) if t < 0.58 => Style::Canal,
				(Housing::ShopLane | Housing::Arcade, t) if t < 0.43 => Style::Ridge,
				(_, t) if t < 0.72 => Style::Clock,
				(_, t) if t < 0.86 => Style::Rain,
				_ => Style::Canal,
			};
			homes.push(Home {
				at: v(x, 0., z),
				yaw,
				style: Some(style),
				a: 3.85,
				b: 4.25,
				side: if hash.unit(321 + id) < 0.5 { -1. } else { 1. },
				court: 0.,
				raised: false,
				loft_count: None,
				alley: None,
				bridge: None,
			});
		}
	}
	render(q, seed, distant, homes);
}

/// Two market lanes on separate landings. The middle files of shops
/// break on opposite sides so the descent turns twice between doors.
pub(in crate::quarters) fn alley(seed: u32, rise: f32, distant: bool) -> Quarter {
	let mut q = terraces(rise);
	let hash = SeededHash::new(seed);
	let hand = if hash.unit(170) < 0.5 { 1. } else { -1. };

	let mut homes = Vec::with_capacity(18);
	for end in [-1., 1.] {
		let y = if end < 0. { 0. } else { rise };
		let z = Housing::LANDING * end;
		let first = homes.len();
		for inner in [false, true] {
			let xs: &[f32] =
				if inner { &[-19.2, -10.5, -1.85, 10.5, 19.2] } else { &[-16.7, -6.6, 6.6, 16.7] };
			let face = if inner { -end } else { end };
			for &x in xs {
				let k = homes.len() as u32;
				// Keep the narrow party-wall gaps nearly parallel. Let the
				// outer file follow a more uneven building line.
				let setback = if inner { 10.86 } else { 26.25 };
				let angle = (hash.unit(205 + k) - 0.5) * if inner { 0.065 } else { 0.19 };
				let pos = v(x * hand * end, y, end * (setback + 2.04 * (hash.unit(90 + k) - 0.5)));
				let tall = hash.unit(120 + k);
				homes.push(Home {
					at: pos,
					yaw: angle + if face > 0. { 0. } else { PI },
					style: Some(if hash.unit(30 + k) < 0.55 { Style::Canal } else { Style::Clock }),
					loft_count: Some(if tall < 0.18 {
						1
					} else if tall < 0.56 {
						2
					} else if tall < 0.88 {
						3
					} else {
						4
					}),
					a: 3.65 + 0.23 * hash.unit(60 + k),
					b: 4.13,
					side: if hash.unit(320 + k) < 0.5 { -1. } else { 1. },
					raised: false,
					court: 0.,
					alley: None,
					bridge: None,
				});
			}
		}
		if !distant {
			q.court_walks.push(std::array::from_fn(|i| {
				let x = if i < 5 { i } else { 9 - i };
				v(9. * (x as f32 - 2.), y, z + if i < 5 { -0.74 } else { 0.74 })
			}));
			// Run lines from front to front. Fixed length poles can extend
			// through a recessed facade into the returning loft stair.
			for (outer, inner) in [(0, 4), (3, 8)] {
				let anchor = |h: Home| h.at - h.axis() * h.b + Vec3::Y * 4.75;
				let a = anchor(homes[first + outer]);
				let b = anchor(homes[first + inner]);
				q.beam(a, b, 0.055, wood(0x604033));
				let line = b - a;
				for i in 0..5 {
					let dye = [0xb64435, 0xefac4c, 0x246b68][(i + first + outer) % 3];
					q.rot(
						a.lerp(b, 0.22 + 0.14 * i as f32) - Vec3::Y * 0.5,
						v(0.04, 1., line.length() * 0.11),
						Quat::from_rotation_y(line.x.atan2(line.z)),
						matte(dye),
					);
				}
			}
		}
	}
	// Reclaim the wide ends of the slope for raised work yards. Keep
	// both bends clear and alternate a drying shelter with a kitchen garden.
	for side in [-1., 1.] {
		let base = v(side * 15.7, rise * 0.5 + rise.abs() * 0.5, 0.);
		q.section(base, 0., |q| yard(q, side, side == hand, distant));
	}
	render(&mut q, seed, distant, homes);
	q
}

fn yard(q: &mut Quarter, side: f32, covered: bool, distant: bool) {
	let brick = flagstone(0xaf7552);
	q.block(v(0., -0.77, 0.), v(12., 1.82, 7.6), brick);
	q.block(v(0., 0.15, 0.), v(12.18, 0.12, 7.72), LIME);
	for z in [-3.55, 3.55] {
		q.block(v(0., 0.59, z), v(12., 0.86, 0.42), brick);
		q.block(v(0., 1.05, z), v(12.22, 0.13, 0.56), JADE);
	}
	if covered {
		for x in [-4., 0., 4.] {
			for z in [-2.55, 2.55] {
				q.block(v(x, 1.86, z), v(0.33, 3.36, 0.33), DARK);
			}
		}
		if distant {
			q.block(v(0., 3.81, 0.), v(10.4, 0.74, 6.83), 0x36605f);
		} else {
			q.giwa(v(0., 3.54, 0.), 10.4, 6.83, 1.75, 0x36605f);
			for x in [-2.8, 1.5] {
				q.section(v(x, 0.21, 0.), 0., |q| {
					textiles::rack(q, if x < 0. { 0x9e4038 } else { 0x237878 })
				});
			}
		}
	} else {
		for i in 0..3 {
			let x = (i as f32 - 1.) * 3.5;
			q.block(v(x, 0.43, 0.), v(2.73, 0.51, 4.82), wood(0x664334));
			for z in [-1.5, 0., 1.5] {
				q.ball(
					v(x, 0.79, z),
					v(1.32, 0.56, 0.84),
					matte(if i == 0 { 0x8b9845 } else { 0x5a813f }),
				);
			}
		}
		if !distant {
			q.trees.push(q.point(v(3.5 * side, 0.68, 0.)));
		}
	}
}

fn render(q: &mut Quarter, seed: u32, distant: bool, homes: Vec<Home>) {
	let plan = HollowPlan { seed, homes: homes.into_boxed_slice(), chime: None };
	for id in plan.rooms() {
		let h = plan.home(id);
		let Some(style) = h.style else { continue };
		let k = plan.hash(id);
		let trade = plan.trade(id);
		q.section(h.at, h.yaw, |q| {
			if !distant {
				confluence::build(q, h, style, k, trade);
				return;
			}
			let (n, rise) = h.lofts(k);
			let roof = houses::EAVES + rise * f32::from(n.max(u8::from(style == Style::Rain)));
			let trim = match style {
				Style::Rain => 0x984d32,
				Style::Canal => 0x367776,
				Style::Ridge => 0x28404d,
				Style::Clock => 0x804136,
			};
			q.block(v(0., roof * 0.5, 0.), v(h.a * 2., roof, h.b * 2.), style.wall(k, trade));
			q.block(v(0., roof + 0.2, 0.), v(8.6, 0.53, 9.4), trim);
			q.block(v(0., 1.51, -h.b), v(5.7, 2.2, 0.14), 0x452e2b);
			q.block(v(0., 2.67, -h.b - 0.4), v(7., 0.25, 1.1), trim);
			for j in 0..n {
				q.block(
					v(0., roof - rise * f32::from(j) - 1.32, -h.b),
					v(5.95, 1.35, 0.4),
					0x304348,
				);
			}
			if style == Style::Ridge || style == Style::Clock {
				for side in [-1., 1.] {
					q.rot(
						v(0., roof + 0.86, side * 2.3),
						v(9., 0.39, 5.12),
						Quat::from_rotation_x(side * 0.30),
						trim,
					);
				}
				q.block(v(0., roof + 1.65, 0.), v(9.3, 0.26, 0.36), 0x9f7352);
			} else {
				q.block(v(2.4, roof + 0.76, 1.6), v(2.65, 1.46, 2.65), style.wall(k, trade));
				q.block(v(2.4, roof + 1.46, 1.6), v(2.97, 0.23, 2.97), trim);
			}
			for side in [-1., 1.] {
				q.block(v(side * 3.4, 1.39, -h.b - 0.4), v(0.3, 2.78, 0.28), 0x60432e);
				q.block(v(side * h.a, 1.47, 0.), v(0.16, 1.37, 3.51), 0x5a493c);
				for j in 0..n {
					let roof = roof - rise * f32::from(j);
					q.block(v(side * h.a, roof - 1.26, 0.), v(0.26, 1.29, 5.71), 0x45545a);
					q.block(v(side * 1.65, roof - 1.26, h.b), v(2.16, 1.17, 0.25), 0x50463e);
				}
			}
		});
	}
	if !distant {
		q.hollow = Some(plan);
	}
}

pub(super) fn terraces(rise: f32) -> Quarter {
	let mut q = Quarter { lowest_floor: rise.min(0.), ..Quarter::default() };
	let flags = Finish::StreetFlags.tint(0xc8976a);
	for end in [-1., 1.] {
		let y = if end < 0. { 0. } else { rise };
		let z = Housing::LANDING * end;
		q.block(v(0., y - 1.6, z), v(48., 3.2, 32. - Housing::RAMP), flags);
		q.block(v(0., y - 0.56, end * 33.5), v(4.6, 1.12, 3.4), flagstone(0xc6946b));
	}
	let run = 2. * Housing::RAMP;
	let pitch = Quat::from_rotation_x(-rise.atan2(run));
	q.rot(
		v(0., rise * 0.5, 0.) - pitch * Vec3::Y * 0.72,
		v(48., 1.44, run.hypot(rise) + 0.03),
		pitch,
		flags,
	);

	q
}
