//! Recessed fan-shaped rooms. Keep a spine between the two doors free
//! even when every neighbouring stall has its merchandise loaded.
use super::*;
use Trade::*;

pub(super) fn shell(q: &mut Quarter, p: RingPlan, id: RingRoom) {
	let job = p.trade(id);
	let dye = p.dye(id.0);
	let up = p.lift(id);
	let inner = matches!(job, Auction | Store);
	if up > 0. {
		arc(q, 0., 18, 20.16, 75, up, 0.56, wood(0x76412c));
		for (r, f, y) in [
			(14.41, 97, 0.18),
			(14.83, 97, 0.36),
			(15.12, 98, 0.54),
			(20.58, 97, 0.36),
			(21., 98, 0.18),
		] {
			arc(q, 0., 18, r, f, y, y + 0.017, if y == 0.36 { BRONZE } else { BONE });
		}
	}
	for sign in [-1., 1.] {
		// One radial partition per boundary, including the ends at light wells.
		if sign > 0. || id.bay() % 5 == 1 {
			q.section(Vec3::ZERO, sign * 9f32.to_radians(), |q| {
				q.block(v(0., 2.1, 17.49), v(0.17, 4.2, 6.84), if inner { SHADE } else { BONE });
				q.block(v(0., 0.71, 17.48), v(0.24, 1.42, 6.85), DARK);
				q.block(v(0., 1.44, 17.48), v(0.26, 0.08, 6.85), GOLD);
			});
		}
		// The show face looks onto the well, the narrow door onto the cartway.
		q.block(v(sign * 2.01, 2.1, 20.61), v(2.26, 4.2, 0.32), if inner { DARK } else { BONE });
		q.block(v(sign * 0.93, 1.55, 20.4), v(0.12, 3.1, 0.16), BRONZE);
		let w = if inner { 1.14 } else { 0.51 };
		q.block(
			v(sign * (2.17 - w * 0.5), 2.04, 14.47),
			v(w, 4.08, 0.89),
			if inner { BONE } else { PATINA },
		);
		q.block(v(sign * (2.17 - w), 1.83, 14.02), v(0.116, 3.66, 0.31), DARK);
		q.block(v(sign * 1.99, 1.96, 13.91), v(0.128, 3.92, 0.15), GOLD);
	}
	q.block(v(0., 3.72, 20.6), v(2., 0.89, 0.41), DARK);
	q.block(v(0., 3.97, 14.51), v(4.42, 0.43, 1.), DARK);
	q.block(v(0., 3.7, 14.12), v(4.34, 0.13, 0.44), BRONZE);
	if inner {
		q.arc(v(0., 2.87, 14.37), v(1.13, 1.02, 0.97), Quat::IDENTITY, 180, 82, BRONZE);
		q.instance(Form::Shard, v(0., 3.65, 13.72), v(0.42, 0.91, 0.32), Quat::IDENTITY, LIGHT);
	} else {
		q.arc_sail(v(0., 3.08, 12.94), v(0., 3.82, 14.29), 3.53, 0.26, Finish::Brocade.tint(dye));
		q.block(v(0., 3.05, 12.94), v(3.59, 0.13, 0.095), GOLD);
	}
	// Exposed glazed reveals and hanging lamps stay with the building.
	let s = if id.bay() % 2 == 0 { 1. } else { -1. };
	q.beam(v(s * 1.42, 4.1, 16.51), v(s * 1.42, 3., 16.51), 0.049, BRONZE);
	q.ball(v(s * 1.42, 2.87, 16.51), v(0.18, 0.35, 0.18), LIGHT);
	frontage(q, job, s, dye);
	if job == Store {
		// A second threshold hides the shelves from the public gallery.
		for x in [-1., 1.] {
			q.block(v(x * 1.82, 2.06, 17.46), v(1.81, 4.12, 0.23), wood(0x5c342e));
			q.block(v(x * 0.95, 1.79, 17.31), v(0.093, 3.58, 0.12), BRONZE);
		}
		q.block(v(0., 3.64, 17.46), v(1.93, 0.96, 0.25), SHADE);
	}
}

// Leave a sample on the public side of the threshold. From across
// the well the goods inside are usually outside the streaming radius.
fn frontage(q: &mut Quarter, job: Trade, side: f32, dye: u32) {
	let silk = Finish::Brocade.tint(dye);
	if job == Store {
		return;
	}
	let pos = v(side * 1.27, 0., 13.41);
	q.block(
		pos + Vec3::Y * 0.41,
		v(1.18, 0.82, 0.74),
		if job == Auction { DARK } else { wood(0x854a34) },
	);
	q.block(pos + Vec3::Y * 0.84, v(1.26, 0.1, 0.82), GOLD);
	q.block(pos + v(0., 0.58, -0.426), v(0.74, 0.68, 0.04), silk);
	match job {
		Wholesale | Loom => {
			for (i, x) in [-0.4, 0., 0.4].into_iter().enumerate() {
				let h = if i == 1 {
					1.45
				} else if job == Loom {
					1.13
				} else {
					0.81
				};
				let at = pos + Vec3::X * x;
				q.cylinder(
					at + Vec3::Y * (0.89 + h * 0.5),
					0.194,
					h,
					if i == 1 { cloth(0xe69e54) } else { silk },
				);
				q.cylinder(at + Vec3::Y * (0.90 + h), 0.073, 0.15, BRONZE);
			}
		}
		Tea | Ceramics => {
			let shape = if job == Tea { Ware::Flask } else { Ware::Storage };
			for x in [-0.31, 0.31] {
				q.instance(
					Form::Ware(shape),
					pos + v(x, 0.89, 0.),
					v(0.29, if x > 0. { 1.09 } else { 0.74 }, 0.29),
					Quat::IDENTITY,
					if x > 0. { glaze(dye) } else { glaze(0x67c8be) },
				);
			}
		}
		Auction => {
			q.instance(
				Form::Shard,
				pos + Vec3::Y * 1.57,
				v(0.49, 1.36, 0.57),
				Quat::IDENTITY,
				glaze(0x5bc5b5),
			);
			q.torus(pos + Vec3::Y * 1.38, 0.42, 0.047, Quat::IDENTITY, GOLD);
		}
		Store => unreachable!(),
	}
}

pub(super) fn goods(q: &mut Quarter, p: RingPlan, id: RingRoom) {
	let dye = p.dye(id.0);
	let job = p.trade(id);
	q.group(Detail::Hall, |q| {
		q.block(v(0., 0.016, 17.45), v(1.61, 0.037, 4.36), Finish::Brocade.tint(dye));
		for z in [15.43, 19.47] {
			q.block(v(0., 0.04, z), v(1.62, 0.022, 0.075), cloth(0xedb966));
		}
		for s in [-1., 1.] {
			q.section(v(1.83 * s, 0., 17.89), -s * FRAC_PI_2, |q| match job {
				Wholesale | Store => stock(q, p, id, s, job == Store),
				Ceramics => pots(q, dye, s),
				Loom if s > 0. => textiles::loom(q, dye, 0xe6ba74),
				Loom => {
					for i in -3..=3 {
						let x = i as f32 * 0.44;
						q.cylinder(
							v(x, 1.09, 0.),
							0.19,
							2.18,
							Finish::Brocade.tint(p.dye((id.0 as i32 + i + 3) as u8)),
						);
						q.cylinder(v(x, 2.19, 0.), 0.09, 0.11, BRONZE);
					}
				}
				Tea => {
					furniture::table(q);
					furniture::meal(q);
					q.block(v(0., 0.26, 0.81), v(3.31, 0.52, 0.32), wood(0x743827));
					q.block(v(0., 0.55, 0.81), v(3.32, 0.1, 0.34), cloth(dye));
				}
				Auction if s > 0. => {
					furniture::table(q);
					furniture::scrolls(q);
					q.instance(
						Form::Shard,
						v(0., 1.55, 0.),
						v(0.46, 1.2, 0.55),
						Quat::IDENTITY,
						glaze(0x43b6ad),
					);
					for h in [1., 2.78] {
						q.torus(v(0., h, 0.), 0.6, 0.045, Quat::IDENTITY, GOLD);
					}
					for x in [-0.6, 0.6] {
						q.cylinder(v(x, 2.77, 0.), 0.035, 1.74, BRONZE);
					}
				}
				Auction => {
					for j in -1..=1 {
						let p = Vec3::X * (j as f32 * 1.19);
						q.block(p + v(0., 0.29, 0.), v(1.06, 0.58, 0.87), wood(0x764236));
						q.block(p + v(0., 0.6, 0.), v(1.1, 0.16, 0.9), cloth(dye));
						q.batter(p + v(0., 0.91, -0.37), v(1.11, 1.82, 0.23), 0.68, DARK);
					}
				}
			});
		}
	});
}
fn stock(q: &mut Quarter, p: RingPlan, id: RingRoom, s: f32, hidden: bool) {
	for i in 0..3 {
		let x = if hidden { s * (0.43 + 0.71 * i as f32) } else { i as f32 * 1.27 - 1.26 };
		let count = 2 + (p.roll(810 + id.0 as u32 * 3 + i) * 3.) as usize;
		for j in 0..count {
			let at = v(x, 0.24 + 0.49 * j as f32, 0.);
			let tone = p.dye(id.0 + j as u8 + i as u8);
			q.block(
				at,
				v(if hidden { 0.66 } else { 1.21 }, 0.46, 1.09),
				if hidden { wood(0x854837) } else { cloth(tone) },
			);
			for dx in [-0.21, 0.21] {
				q.block(
					at + Vec3::X * dx,
					v(0.055, 0.49, 1.12),
					if hidden { BRONZE } else { cloth(0xefd096) },
				);
			}
		}
	}
}
fn pots(q: &mut Quarter, dye: u32, s: f32) {
	furniture::table(q);
	q.group(Detail::Workroom, |q| {
		for i in -2..=2 {
			let x = 0.68 * i as f32;
			let m = if i % 2 == 0 { glaze(dye) } else { DARK };
			let h = if s > 0. { 0.62 } else { 0.38 };
			q.cone(v(x, 0.96 + h * 0.5, 0.), 0.17, 0.305, h, m);
			q.cone(v(x, 1.07 + h, 0.), 0.305, 0.12, 0.22, m);
			q.cylinder(v(x, 1.3 + h, 0.), 0.137, 0.26, m);
			q.cylinder(v(x, 1.44 + h, 0.), 0.172, 0.066, GOLD);
		}
	});
}
