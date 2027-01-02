//! Four attached runs on two terraces. Some entries split around a public
//! well, with the party walls of each wing turning toward the cross lane.
use super::*;
use houses::{Style, EAVES};

const POST: u32 = wood(0x563529);
const CAP: u32 = wood(0x905530);
const SHADOW: u32 = glaze(0x263634);
const COPPER: u32 = brass(0xb38448);
const HALF_GATE: f32 = 1.84;
const HALF_LANE: f32 = 2.52;
const TURN: f32 = 14.65;

// The two terraces can have different street plans. Keep the inner
// gates fixed so the ramp and its service frontage work with either plan.
pub(super) fn fork(seed: u32, end: f32) -> bool {
	SeededHash::new(seed).unit(if end < 0. { 171 } else { 172 }) < 0.62
}

pub(super) fn lane(seed: u32, end: f32, x: f32) -> f32 {
	if fork(seed, end) {
		return end * (15.95 - 1.34 * (x.abs() / 18.).min(1.));
	}
	let phase = SeededHash::new(seed).unit(if end < 0. { 81 } else { 82 }) * TAU;
	end * (Housing::LANDING + 1.57 * (phase + x * 0.137).sin())
}

pub(super) fn turn(seed: u32, end: f32) -> f32 {
	if SeededHash::new(seed).unit(170) < 0.5 {
		TURN * end
	} else {
		-TURN * end
	}
}

pub(in crate::quarters) fn build(seed: u32, rise: f32, distant: bool) -> Quarter {
	let mut q = block::terraces(rise);
	let mut homes = Vec::with_capacity(24);
	let h = SeededHash::new(seed);
	for end in [-1., 1.] {
		let y = if end < 0. { 0. } else { rise };
		let split = fork(seed, end);
		if split {
			q.section(v(0., y, end * 19.9), if end > 0. { 0.27 } else { -0.27 }, |q| {
				well(q, distant)
			});
		}
		rows(&mut q, &mut homes, seed, end, y, distant);
		if !distant {
			if split {
				// Residents enter by one branch of the well and leave by
				// the other. The cross lane remains a direct through route.
				q.court_walks.push(
					[
						(-0.5, 29.),
						(-0.5, 22.95),
						(-3.2, 20.8),
						(-6., 18.),
						(-6., 15.6),
						(6., 15.6),
						(6., 18.),
						(3.2, 20.8),
						(0.5, 22.95),
						(0.5, 29.),
					]
					.map(|(x, z)| v(x, y, end * z)),
				);
			} else {
				q.court_walks.push(std::array::from_fn(|i| {
					let x = (if i < 5 { i } else { 9 - i }) as f32 * 10. - 20.;
					v(x, y, lane(seed, end, x) + if i < 5 { -0.36 } else { 0.36 })
				}));
			}
			// A dark gutter holds the curve together at the little squares.
			for i in -12..12 {
				// Lay the inset strip flat. A rolled square beam exposes a
				// corner above the paving on the sharper bends.
				let at = |x: f32| v(x, y - 0.02, lane(seed, end, x));
				let a = at(2. * i as f32);
				let b = at(2. * (i + 1) as f32);
				let d = b - a;
				q.rot(
					a.midpoint(b),
					v(d.length(), 0.052, 0.16),
					Quat::from_rotation_y(-d.z.atan2(d.x)),
					flagstone(0x927158),
				);
			}
		}
	}
	service_lane(&mut q, h, rise, turn(seed, 1.), distant);
	let plan = HollowPlan { homes: homes.into_boxed_slice(), seed, chime: None };
	for id in plan.rooms() {
		let home = plan.home(id);
		q.section(home.at, home.yaw, |q| house(q, home, plan.hash(id), plan.trade(id), distant));
	}
	if !distant {
		q.hollow = Some(plan);
	}
	q
}

fn rows(q: &mut Quarter, homes: &mut Vec<Home>, seed: u32, end: f32, y: f32, distant: bool) {
	let h = SeededHash::new(seed);
	let split = fork(seed, end);
	for inner in [false, true] {
		let door = if inner { turn(seed, end) } else { 0. };
		let rear = if inner { Housing::RAMP } else { 32. };
		let face = if inner { -end } else { end };
		for s in [-1., 1.] {
			let start = door + s * HALF_GATE;
			// Swing a whole run about the jamb. The deepest corner
			// touches the rear boundary. At maximum sweep the last
			// shop still clears the opposite row and cross lane.
			let wing = split && !inner;
			let angle =
				if wing { (18. + 8. * h.unit(180 + homes.len() as u32)).to_radians() } else { 0. };
			let (sin, cos) = angle.sin_cos();
			let length = if wing { 19.5 } else { 24. - start * s };
			let depth = 8.2;
			if wing {
				// Close the wedge between gate and sloping party wall.
				let w = depth * sin;
				let x = s * (HALF_GATE + w * 0.5);
				q.block(
					v(x, y + 1.7, end * 31.87),
					v(w, 3.4, 0.26),
					Finish::WornLime.tint(0xd6ae7f),
				);
				q.block(v(x, y + 3.44, end * 31.83), v(w, 0.18, 0.4), CAP);
			}
			let count = if wing { 3 } else { (length / 7.4).round() as usize };
			// Use the exact boundary of the last plot as the start of
			// the next one, including the two returns against the gate.
			let mut edge = start;
			for j in 1..=count {
				let i = homes.len() as u32;
				let shift = if j == count { 0. } else { (h.unit(240 + i) - 0.5) * 0.58 };
				let next = start + s * (length * j as f32 / count as f32 + shift);
				let x = (edge + next) * 0.5;
				let front = if split {
					end * (13. + 0.58 * (1. - x.abs() / 24.) + h.unit(30 + i) * 0.24)
				} else {
					lane(seed, end, x) + face * (HALF_LANE + h.unit(30 + i) * 0.34)
				};
				let back = end * rear;
				let n = 1 + (h.unit(140 + i) * 2.95 + h.unit(390 + i) * 0.97) as u8;
				let (at, b) = if wing {
					let u = (x - start).abs();
					let b = depth * 0.5;
					(v(s * (HALF_GATE + u * cos + b * sin), y, end * (rear - b * cos - u * sin)), b)
				} else {
					(v(x, y, (front + back) * 0.5), (back - front).abs() * 0.5)
				};
				homes.push(Home {
					at,
					b,
					yaw: (if face > 0. { 0. } else { PI }) + s * end * angle,
					a: (next - edge).abs() * 0.5,
					style: Some(Style::Ridge),
					loft_count: Some(n),
					raised: false,
					side: if h.unit(190 + i) < 0.5 { -1. } else { 1. },
					court: 0.,
					bridge: None,
					alley: None,
				});
				edge = next;
			}
		}
		let at = v(door, y, end * (rear + if inner { 2.4 } else { -2.4 }));
		q.section(at, if face < 0. { PI } else { 0. }, |q| passage(q, distant));
	}
}

// A covered well divides the approach into two oblique streets.
fn well(q: &mut Quarter, distant: bool) {
	let blue = glaze(0x247579);
	q.block(v(0., 0.32, 0.), v(2.54, 0.64, 2.54), ashlar(0xc3946a));
	q.block(v(0., 3.24, 0.), v(3.74, 0.22, 3.74), blue);
	// A drum hides the lower half of the cap from the street.
	q.cylinder(v(0., 3.59, 0.), 1.56, 0.49, blue);
	q.ball(v(0., 3.8, 0.), v(1.55, 0.76, 1.55), blue);
	for x in [-1., 1.] {
		for z in [-1., 1.] {
			q.block(v(x, 1.86, z), v(0.2, 2.64, 0.2), POST);
		}
	}
	if distant {
		return;
	}
	q.cylinder(v(0., 3.68, 0.), 1.60, 0.10, COPPER);
	q.block(v(0., 3.10, 0.), v(3.82, 0.09, 3.82), CAP);
	q.block(v(0., 0.66, 0.), v(1.86, 0.08, 1.86), Finish::Pool.tint(0x2c6666));
	for s in [-1., 1.] {
		let rim = ashlar(0xe6c897);
		q.block(v(0., 0.71, s * 1.16), v(2.74, 0.21, 0.46), rim);
		q.block(v(s * 1.16, 0.71, 0.), v(0.46, 0.21, 1.86), rim);
		q.block(v(0., 2.99, s), v(3.56, 0.24, 0.23), CAP);
		q.block(v(s, 2.99, 0.), v(0.23, 0.24, 3.56), CAP);
	}
	q.cylinder(v(0., 4.66, 0.), 0.11, 0.45, COPPER);
	q.ball(v(0., 4.85, 0.), Vec3::splat(0.22), COPPER);
}

// Corbelled rooms straddle the passage, without filling its walking volume.
fn passage(q: &mut Quarter, distant: bool) {
	let wall = Finish::WornLime.tint(0xd6ae7f);
	q.block(v(0., 5.35, 0.), v(2. * HALF_GATE, 4.1, 4.8), wall);
	q.block(v(0., 7.43, 0.), v(3.81, 0.28, 5.18), POST);
	if distant {
		return;
	}
	for side in [-1., 1.] {
		q.block(v(side * (HALF_GATE - 0.1), 1.7, 0.), v(0.22, 3.4, 4.8), wall);
		for i in 0..3 {
			let w = 0.45 + i as f32 * 0.38;
			q.block(
				v(side * (HALF_GATE - w * 0.5), 2.74 + 0.225 * i as f32, 0.),
				v(w, 0.23, 4.92),
				CAP,
			);
		}
		let p = v(0., 5.35, side * 2.43);
		q.block(p, v(2., 1.9, 0.13), SHADOW);
		for x in -3..=3 {
			q.block(p + v(0.29 * x as f32, 0., side * 0.09), v(0.08, 1.97, 0.11), CAP);
		}
		q.block(p - Vec3::Y, v(2.34, 0.16, 0.58), POST);
	}
	q.block(v(0., 3.2, 0.), v(3.66, 0.23, 4.95), POST);
	q.ball(Vec3::Y * 2.95, Vec3::splat(0.18), AMBER);
}

// Stock rooms and dyers’ stalls face the cross passage. Their ends leave
// only the two offset crossings open on the backs of the residential rows.
fn service_lane(q: &mut Quarter, hash: SeededHash, rise: f32, turn: f32, distant: bool) {
	for end in [-1., 1.] {
		let y = if end < 0. { 0. } else { rise };
		let gate = end * turn;
		for side in [-1., 1.] {
			let left = gate + side * HALF_GATE;
			let w = 24. - left * side;
			let x = left + side * w * 0.5;
			let color = Finish::WornLime.tint(if side < 0. { 0xb47752 } else { 0xdcba86 });
			q.block(v(x, y + 1.2, end * 3.68), v(w, 5.22, 2.64), color);
			q.block(v(x, y + 3.87, end * 3.54), v(w, 0.22, 2.92), CAP);
			if distant {
				continue;
			}
			// Follow the ramp at each threshold. Long awnings project
			// across the lane only above the highest possible walking level.
			let count = (w / 5.1).round() as u32;
			for j in 0..count {
				let id = j + if end < 0. { 620 } else { 650 } + if side < 0. { 0 } else { 12 };
				let x = left + side * (j as f32 + 0.5) * w / count as f32;
				let floor = rise * (0.5 + end * 0.236);
				let dye = [0x963732, 0x237575, 0xe09b47, 0x354762][(hash.unit(id) * 3.99) as usize];
				let yaw = if end > 0. { 0. } else { PI };
				q.section(v(x, floor, end * 2.34), yaw, |q| {
					let choice = hash.unit(id + 90);
					if choice < 0.34 {
						q.block(v(0., 1.12, -0.035), v(1.99, 2.68, 0.14), POST);
						q.block(v(0., 1.1, -0.12), v(1.72, 2.49, 0.09), lacquer(dye));
						for y in [0.5, 1.88] {
							q.block(v(0., y, -0.18), v(1.79, 0.12, 0.09), DARK);
						}
						q.torus(
							v(0.61, 1.16, -0.27),
							0.12,
							0.036,
							Quat::from_rotation_x(FRAC_PI_2),
							COPPER,
						);
					} else if choice < 0.69 {
						q.block(v(0., 1.64, -0.085), v(3.08, 1.49, 0.18), SHADOW);
						q.block(v(0., 0.43, -0.32), v(3.11, 1.19, 0.69), ashlar(0xaa8765));
						q.block(v(0., 1.02, -0.4), v(3.39, 0.12, 0.85), CAP);
						for i in -2..=2 {
							let r = 0.14 + hash.unit(id * 5 + (i + 2) as u32) * 0.12;
							let p = v(i as f32 * 0.54, 1.07 + r, -0.49);
							q.ball(
								p,
								v(r, r * 1.23, r),
								glaze(if i % 2 == 0 { dye } else { 0xd2ac6a }),
							);
							q.cylinder(p + Vec3::Y * r, r * 0.58, 0.15, glaze(0x7e493b));
						}
					} else {
						q.block(v(0., 2.54, -0.24), v(3.79, 0.15, 0.16), POST);
						for i in -1..=1 {
							let p = v(i as f32 * 1.12, 1.54, -0.24);
							q.block(
								p,
								v(1., 2., 0.071),
								cloth(if i == 0 { 0xc49446 } else { dye }),
							);
							for sign in [-1., 1.] {
								q.block(
									p + v(0., sign * 0.79, -0.045),
									v(1., 0.093, 0.03),
									cloth(0xf1ce8a),
								);
							}
							q.rot(
								p - Vec3::Z * 0.05,
								v(0.54, 0.54, 0.035),
								Quat::from_rotation_z(PI / 4.),
								cloth(0xf2ca87),
							);
						}
					}
					if choice > 0.34 {
						for i in -2..=2 {
							let x = i as f32 * 0.715;
							let c = cloth(if i % 2 == 0 { dye } else { 0xecc592 });
							q.rot(
								v(x, 2.91, -0.76),
								v(0.72, 0.087, 1.69),
								Quat::from_rotation_x(-0.21),
								c,
							);
							q.block(v(x, 2.64, -1.57), v(0.714, 0.24, 0.082), c);
						}
					}
				});
			}
		}
	}
}

// Timber fronts under weathered plaster, with projecting screens and
// turned shutters. A common wall line runs unbroken to the next door.
fn house(q: &mut Quarter, h: Home, k: SeededHash, trade: u32, distant: bool) {
	let (a, b) = (h.a, h.b);
	let (n, rise) = h.lofts(k);
	let roof = EAVES + f32::from(n) * rise;
	let tone =
		[0xc99060, 0xe0b781, 0xe6d8af, 0xbc7552, 0x86ada9, 0xcfa87f][(k.unit(81) * 5.99) as usize];
	let lime = Finish::WornLime.tint(tone);
	let paint = [0x286764, 0x9c4832, 0x284f70, 0x485d49][trade as usize];
	let trim = lacquer(paint);
	let offset = if k.unit(125) < 0.48 { 0.55 } else { 0.12 };
	if distant {
		q.block(v(0., roof * 0.5, 0.), v(2. * a, roof, 2. * b), tone);
		q.block(v(0., 1.33, -b), v(a * 1.64, 2.62, 0.21), 0x5c3729);
		for i in 0..n {
			let y = EAVES + (f32::from(i) + 0.5) * rise;
			q.block(v(0., y, -b), v(1.56 * a, rise * 0.52, offset * 2.), paint);
			q.block(v(0., y, b), v(a, 1.1, 0.19), 0x51423a);
		}
	} else {
		q.block(v(0., 0.017, 0.), v(a * 2., 0.034, b * 2.), wood(0xb98757));
		for s in [-1., 1.] {
			q.block(v(s * (a - 0.07), EAVES * 0.5, 0.), v(0.14, EAVES, b * 2.), lime);
			let x = s * (a + 1.04) * 0.5;
			q.block(v(x, 1.4, -b + 0.052), v(a - 1.04, 2.8, 0.104), lime);
			q.block(v(x, 0.48, -b - 0.09), v(a - 1.1, 0.96, 0.3), ashlar(0x9d7657));
			q.block(v(x, 1.65, -b - 0.06), v(a - 1.46, 1.24, 0.14), SHADOW);
			q.block(v(x, 1., -b - 0.23), v(a - 1.18, 0.12, 0.61), POST);
			for u in [1.06, a - 0.16] {
				q.block(v(s * u, 1.36, -b - 0.08), v(0.19, 2.72, 0.25), POST);
			}
		}
		q.block(v(0., 2.56, -b), v(2. * a, 0.45, 0.38), trim);
		q.block(v(0., 2.78, -b), v(2. * a, 0.18, 0.73), POST);
		confluence::finish(q, h, Style::Ridge, k, trade, tone);
		for i in 0..n {
			let y = EAVES + f32::from(i) * rise;
			let front = -b - offset;
			q.block(
				v(0., y + rise * 0.5, front + offset * 0.5),
				v(2. * a - 0.1, rise, offset),
				lime,
			);
			q.block(v(0., y, front), v(2. * a, 0.14, 0.38), POST);
			for s in [-1., 1.] {
				let p = v(s * a * 0.48, y + rise * 0.53, front - 0.056);
				q.block(p, v(1.39, 1.55, 0.14), SHADOW);
				for edge in [-1., 1.] {
					q.rot(
						p + v(edge * 0.94, 0., -0.18),
						v(0.55, 1.6, 0.092),
						Quat::from_rotation_y(edge * (0.32 + k.unit(15) * 0.64)),
						trim,
					);
					q.block(p + Vec3::Y * 0.82 * edge, v(1.84, 0.13, 0.52), CAP);
				}
				q.block(p - Vec3::Z * 0.1, v(0.081, 1.57, 0.085), CAP);
				if i == 0 && offset > 0.4 {
					q.block(p + v(0., -0.62, -0.26), v(1.68, 0.35, 0.45), trim);
					q.ball(p + v(0., -0.39, -0.31), v(0.76, 0.24, 0.19), matte(0x72814b));
				}
			}
		}
	}
	q.block(
		v(0., roof + 0.08, -offset * 0.5),
		v(2. * a, 0.22, 2. * b + offset + 0.43),
		if distant { paint } else { trim },
	);
	let clay = [0xc47a4e, 0xa7563d, 0xdfa568, 0xaa6541, 0xc78e69][(k.unit(291) * 4.99) as usize];
	q.block(
		v(0., roof + 0.22, 0.),
		v(2. * a - 0.13, 0.16, 2. * b - 0.16),
		if distant { clay } else { tile(clay) },
	);
	for z in [-b, b] {
		q.block(v(0., roof + 0.42, z), v(2. * a, 0.48, 0.18), if distant { tone } else { lime });
	}
	if k.unit(279) < 0.16 {
		// Seat the cap in a drum above the roof. A full ellipsoid
		// centered on the parapet cuts into the upper stairwell.
		let p = v(0., roof + 0.56, 0.);
		q.cylinder(p + Vec3::Y * 0.20, 2.36, 1.02, lime);
		q.ball(
			p + Vec3::Y * 0.69,
			v(2.14, 1.11, 2.14),
			glaze(if k.unit(121) < 0.5 { 0x306762 } else { 0x9e6344 }),
		);
		q.cylinder(p + Vec3::Y * 1.91, 0.071, 0.74, COPPER);
		q.ball(p + Vec3::Y * 2.3, Vec3::splat(0.19), COPPER);
	} else if k.unit(279) < 0.44 {
		q.block(
			v(a * 0.4, roof + 1.05, 1.),
			v(2.85, 1.98, 3.03),
			if distant { tone } else { lime },
		);
		q.block(
			v(a * 0.4, roof + 2.1, 1.),
			v(3.07, 0.24, 3.32),
			if distant { paint } else { trim },
		);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn attached_frontages_have_one_public_break_per_row() -> anyhow::Result<()> {
		for seed in [0, 1, 2, 42, 73, 1211263422, u32::MAX] {
			let q = build(seed, -1.3, false);
			let plan = q.hollow.ok_or_else(|| anyhow::anyhow!("missing medina rooms"))?;
			assert_eq!(plan.rooms().count(), 24);
			for (i, row) in plan.homes.chunks_exact(6).enumerate() {
				let end = if i < 2 { -1. } else { 1. };
				let inner = i % 2 == 1;
				let gate = if inner { turn(seed, end) } else { 0. };
				if !inner && fork(seed, end) {
					for wing in row.chunks_exact(3) {
						for pair in wing.windows(2) {
							let (a, b) = (pair[0], pair[1]);
							assert_eq!(a.yaw, b.yaw);
							let delta = a.local(b.at.xz());
							assert!(
								delta.y.abs() < 0.001 && (delta.x.abs() - a.a - b.a).abs() < 0.001
							);
						}
						for h in wing {
							assert!(h.axis().x.abs() > 0.3);
							for side in [-h.a, h.a] {
								let back = h.world(side, 0., h.b);
								assert!(back.x.abs() <= 24. && back.z.abs() <= 32.001);
								assert!(h.world(side, 0., -h.b).z.abs() > 16.);
							}
						}
					}
					continue;
				}
				let mut edge = -24.;
				let mut lots = row.to_vec();
				lots.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
				for h in lots {
					if (edge - gate + HALF_GATE).abs() < 0.001 {
						edge += 2. * HALF_GATE;
					}
					assert!((h.at.x - h.a - edge).abs() < 0.001, "seed {seed} row {i}");
					let rear = if inner { Housing::RAMP } else { 32. };
					assert!((h.world(0., 0., h.b).z - rear * end).abs() < 0.001);
					assert!(h.b > 4.);
					edge = h.at.x + h.a;
				}
				assert!((edge - 24.).abs() < 0.001);
			}
		}
		Ok(())
	}
}
