//! Black Weir. A stepped millrace divides two banks of narrow buildings.
//! Crossings lead into the slots between the houses. The two abutments
//! rise above the slate screens and part around the spillway.
use super::*;

mod halls;
mod rooms;

const QUAY: f32 = 0.24;
const FLOOR: f32 = 3.6;
const CENTRE: f32 = 22.;
const FACE: f32 = 6.3;
const CROSSINGS: [f32; 5] = [-25., -8., 19., 48., 67.];

// Each row owns one bridge and both of its landings. The same datum
// sets the treads, cutouts, doorway heads and the gallery deck.
#[derive(Clone, Copy)]
struct Crossing {
	z: f32,
	storeys: usize,
	west: rooms::Trade,
	east: rooms::Trade,
}

impl Crossing {
	fn deck(self) -> f32 {
		QUAY + self.storeys as f32 * FLOOR
	}
}

const PAIRS: [Crossing; 3] = {
	use rooms::Trade::*;
	[
		Crossing { z: CROSSINGS[1], storeys: 6, west: Pump, east: Archive },
		Crossing { z: CROSSINGS[2], storeys: 4, west: Market, east: Exchange },
		Crossing { z: CROSSINGS[3], storeys: 3, west: Dye, east: Inn },
	]
};

const INK: u32 = 0x262438;
const IRON: u32 = 0x34323f;
const SLATE: u32 = 0x474054;
const RUST: u32 = 0x883e31;
const MALACHITE: u32 = 0x23464c;
const GILT: u32 = 0xcd8b4c;
const EMBER: u32 = 0xffac56;

fn stone_face(c: u32) -> u32 {
	Finish::Slate.tint(c)
}

// Anchor the cut at its foot. Positive rake leans towards local +X.
// The same mesh serves as a breakwater, a sun screen or an entire tower.
fn cut(q: &mut Quarter, foot: Vec3, size: Vec3, rake: f32, yaw: f32, finish: u32) {
	let r = Quat::from_rotation_y(yaw) * Quat::from_rotation_z(-rake);
	q.instance(Form::Shard, foot + r * Vec3::Y * (size.y * 0.5), size, r, finish);
}

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let hash = SeededHash::new(seed);
	q.block(vec3(0., -3., 0.), vec3(166., 6., 166.), basalt(0x433f48));
	for side in [-1., 1.] {
		let key = if side < 0. { 10 } else { 110 };
		for (i, (x, z)) in [
			(25., -56.),
			(24., -32.),
			(CENTRE, PAIRS[0].z),
			(CENTRE, PAIRS[1].z),
			(CENTRE, PAIRS[2].z),
			(55., -62.),
			(59., -33.),
			(53., 0.),
			(60., 31.),
			(52., 60.),
		]
		.into_iter()
		.enumerate()
		{
			let k = key + i as u32;
			let phase = hash.unit(k);
			let rise = if i < 5 { 28. + 17. * phase } else { 24. + 38. * phase };
			let colour = if i == 2 {
				if side < 0. {
					MALACHITE
				} else {
					RUST
				}
			} else {
				[0x674038, 0x363340, 0x4d4343, 0x303e4a, 0x573036]
					[(hash.unit(k + 20) * 4.99) as usize]
			};
			let turn = -side * FRAC_PI_2 + (hash.unit(k + 40) - 0.5) * 0.36;
			let pair = PAIRS.iter().find(|pair| pair.z == z && x == CENTRE).copied();
			let yaw = if pair.is_some() { -side * FRAC_PI_2 } else { turn };
			q.section(vec3(side * x, 0., z), yaw, |q| {
				let cap = pair.map_or(0., |c| c.deck() + FLOOR);
				house(q, rise, colour, phase, i >= 5, cap);
				if let Some(c) = pair {
					halls::build(q, c, if side < 0. { c.west } else { c.east });
				}
			});
		}
		bank(q, side);
	}
	headworks(q);
	channel(q);
	// Bridges leave the middle stretch open to the sky.
	for pair in PAIRS {
		q.section(vec3(0., pair.deck(), pair.z), 0., gallery);
	}
	// Stagger the two side walks so an explorer can change towers
	// halfway up, then take a different bridge back to the other quay.
	balcony(q, -1., PAIRS[0].z, PAIRS[1].z);
	balcony(q, 1., PAIRS[1].z, PAIRS[2].z);
	q.view("weir-balcony", vec3(-11.86, 9.08, 15.7), vec3(-10., 8.54, -7.6), 1.19);
	q.view(
		"weir-crossing",
		vec3(-12.8, PAIRS[1].deck() + 1.6, 19.),
		vec3(8., PAIRS[1].deck() + 1.2, 19.6),
		1.23,
	);
	q.view("weir-lookout", vec3(-0.86, PAIRS[0].deck() + 1.74, -8.9), vec3(0., 6., -33.), 1.21);
	q.view("weir-entry", vec3(-6., 1.94, 22.8), vec3(-17.8, 3.15, 19.), 1.15);
	q.view("weir-avenue", vec3(1.2, 2.15, 19.), vec3(-1., 15., -24.), 1.24);
	q.view("weir-skyline", vec3(42., 93., 135.), vec3(0., 23., -9.), 0.91);
	q.view("weir-city", vec3(36., 45., 68.), vec3(-3., 21., -14.), 1.04);
	q.view("weir-pool", vec3(-0.9, 3., -2.), vec3(0., 23., -47.), 1.22);
	q.view("weir-quay", vec3(-5.4, 2., 12.3), vec3(1.2, 9.8, -30.), 1.09);
	q.view("weir-race", vec3(3.9, 2.1, -9.3), vec3(0., 7., -36.), 1.18);
	q.view("weir-cut", vec3(-1., 8., -17.), vec3(22., 14., -1.), 1.21);
	q.view("weir-span", vec3(8., 16., 34.), vec3(-1., 18., -22.), 1.22);
	q.view("weir-basin", vec3(-6., 2.1, -23.), vec3(2., 6., -33.), 1.18);
	q.view("weir-downstream", vec3(-5.2, 2., -10.), vec3(2., 9., 28.), 1.16);
}

fn house(q: &mut Quarter, h: f32, colour: u32, phase: f32, outer: bool, cap: f32) {
	// The glazed core stops below the broken ridge. Each facet casts its
	// own shadow across a narrow strip of recessed windows.
	let h = h.max((cap + 1.) / 0.69);
	let eave = h * 0.69;
	q.block(
		Vec3::Y * (eave + cap) * 0.5,
		vec3(20.2, eave - cap, 12.6),
		Finish::Window.tint(0x122434),
	);
	q.batter(Vec3::Y * eave, vec3(20.42, 0.68, 12.98), 0.94, alloy(INK));
	cut(
		q,
		vec3(0., (eave - 1.2).max(cap), -1.),
		vec3(18., h * 0.30, 9.3),
		-0.11,
		phase * 0.5,
		stone_face(IRON),
	);
	for wall in 0..4 {
		let end = wall % 2 == 1;
		let (depth, span) = if end { (10., 12.6) } else { (6.3, 20.2) };
		let n: usize = if end {
			3
		} else if outer {
			4
		} else {
			6
		};
		let pitch = span / n as f32;
		q.section(Vec3::ZERO, wall as f32 * FRAC_PI_2, |q| {
			for j in 0..=n {
				let x = pitch * j as f32 - 0.5 * span;
				let u = j as f32 / n as f32;
				let hard = (j + wall) % 3 == 0;
				let wave = (u * 4.4 + phase * TAU + wall as f32 * 1.27).sin();
				let height = h * (0.98 + 0.19 * wave + if hard { 0.10 } else { 0. });
				let width = pitch * if hard { 0.91 } else { 0.61 };
				let depth_out = if hard { 4.2 } else { 3.25 };
				// Leave the canal portal open from street to high walk.
				let start = if cap > 0. && !end && j == n / 2 {
					cap
				} else if hard || end {
					0.
				} else {
					3.68
				};
				let foot = vec3(x, start, depth + 0.88);
				// Corner fins must clear the side walks below.
				let rake = if cap > 0.
					&& ((end && (j == 0 || j == n)) || (!end && j.abs_diff(n / 2) == 1))
				{
					0.
				} else {
					0.054 * wave + 0.021
				};
				let ink = if hard {
					colour
				} else if j % 2 == 0 {
					IRON
				} else {
					SLATE
				};
				cut(q, foot, vec3(width, height - start, depth_out), rake, 0., stone_face(ink));
				if hard {
					// A copper knife set into the leading edge of the fin.
					cut(
						q,
						foot + vec3(width * 0.23, 0., depth_out * 0.46),
						vec3(0.17, (height - start) * 0.91, 0.36),
						rake,
						0.,
						alloy(0x966034),
					);
				}
				if j == n || cap > 0. {
					continue;
				}
				let at = vec3(x + pitch * 0.5, 0., depth + 0.12);
				q.block(at + Vec3::Y * 3.48, vec3(pitch, 0.47, 2.32), alloy(0x413038));
				if !outer {
					for k in 1..(eave / 3.8) as usize {
						let y = k as f32 * 3.8;
						q.block(at + Vec3::Y * y, vec3(pitch, 0.24, 0.72), alloy(IRON));
						if (k + j * 3 + wall) % 5 == 1 {
							q.block(
								at + vec3(0., y - 0.19, 0.37),
								vec3(pitch * 0.72, 0.04, 0.07),
								glow(0xc27738),
							);
						}
					}
				}
			}
		});
	}
}

fn bank(q: &mut Quarter, side: f32) {
	// Two dressed quays, with a lower course of blocks at the waterline.
	q.block(vec3(side * 9., 0.12, 16.), vec3(11., 0.24, 105.), flagstone(0x75615a));
	for j in 0..35 {
		let z = 3. * j as f32 - 35.;
		if CROSSINGS.iter().any(|cross| (z - cross).abs() < 3.) {
			continue;
		}
		q.block(vec3(side * 3.79, 0.19, z), vec3(0.67, 0.45, 2.98), basalt(0x51464b));
		q.block(vec3(side * 4.16, 0.25, z), vec3(0.052, 0.04, 2.99), brass(GILT));
	}
	for (i, z) in [-29., -17., -2., 8., 24., 39., 53., 64.].into_iter().enumerate() {
		let root = vec3(side * (8.7 + 0.59 * (i as f32 * 1.92).sin()), 0.24, z);
		q.batter(root + Vec3::Y * 0.28, vec3(2.54, 0.56, 4.92), 0.87, basalt(INK));
		q.block(root + Vec3::Y * 0.54, vec3(2.29, 0.11, 4.45), brass(0x995536));
		q.block(root + Vec3::Y * 0.61, vec3(2.12, 0.06, 4.19), matte(0x31252b));
		q.trees.push(root + Vec3::Y * 0.64);
		for k in 0..6 {
			let angle = k as f32 * 2.4;
			q.foliage(
				root + vec3(0.63 * angle.sin(), 0.67, 1.6 * angle.cos()),
				vec3(0.34, 0.46, 0.68),
				Quat::from_rotation_y(angle),
				if k % 2 == 0 { 0x607444 } else { 0x244738 },
			);
		}
		q.block(root + vec3(-side * 1.34, 0.46, 0.), vec3(0.47, 0.11, 4.1), wood(0x87462b));
		q.block(root + vec3(-side * 1.15, 0.21, 0.), vec3(0.48, 0.42, 3.95), basalt(INK));
	}
}

fn channel(q: &mut Quarter) {
	q.block(vec3(0., 0.043, 16.), vec3(6.98, 0.085, 105.), Finish::Pool.tint(0x103f40));
	for z in CROSSINGS {
		q.section(vec3(0., QUAY - 0.53, z), 0., |q| {
			q.batter(Vec3::Y * 0.30, vec3(7., 0.25, 3.04), 0.94, basalt(INK));
			for j in -5..=5 {
				let x = j as f32 * 0.636;
				q.block(vec3(x, 0.475, 0.), vec3(0.632, 0.11, 3.06), wood(0x8f593d));
			}
			for sign in [-1., 1.] {
				rail(q, sign);
			}
		});
	}
}

// The lower truss doubles as a guard. Keep the middle of each bay
// open so the three walks give different views of the falls.
fn gallery(q: &mut Quarter) {
	let length = 2. * (CENTRE - FACE);
	q.block(-Vec3::Y * 0.24, vec3(length, 0.48, 3.1), wood(0x633e32));
	for side in [-1., 1.] {
		q.block(vec3(0., 0.006, side * 1.02), vec3(length, 0.016, 0.063), brass(GILT));
		for i in -5..=5 {
			let x = i as f32 * length / 11.;
			q.block(vec3(x, 0.5, side * 1.31), vec3(2.52, 0.63, 0.06), cloth(0x843829));
		}
	}
	q.block(Vec3::Y * 3.04, vec3(length, 0.28, 3.46), wood(0x583632));
	for side in [-1., 1.] {
		let z = side * 1.42;
		for (y, w, c) in [
			(-0.12, 0.11, brass(GILT)),
			(0.44, 0.88, alloy(0x293438)),
			(0.95, 0.1, wood(0x995733)),
			(2.82, 0.12, brass(GILT)),
		] {
			q.block(vec3(0., y, z), vec3(length, w, 0.19), c);
		}
		let pitch = length / 11.;
		for j in -5..=5 {
			let x = j as f32 * pitch;
			let d = if j % 2 == 0 { pitch * 0.5 } else { -pitch * 0.5 };
			q.beam(vec3(x - d, 0.08, z), vec3(x + d, 2.91, z), 0.21, alloy(0x91603b));
			if j % 2 == 0 {
				q.block(vec3(x, 2.87, side * 0.91), vec3(1.72, 0.08, 0.09), glow(EMBER));
			}
		}
	}
	for i in 0..3 {
		let z = -1. + i as f32;
		let a = vec3(-13., -0.47, z);
		let b = vec3(13., -0.47, z);
		q.arc_sail(a, b, 0.82, 2.9 + i as f32 * 1.13, cloth([0x93402c, 0xc18439, 0x85322e][i]));
	}
}

fn headworks(q: &mut Quarter) {
	for side in [-1., 1.] {
		let high = if side < 0. { 64. } else { 81. };
		let x = side * 8.42;
		q.block(
			vec3(x, high * 0.32, -46.),
			vec3(11., high * 0.64, 15.),
			Finish::CollectorPane.tint(0x122533),
		);
		for j in 0..5 {
			let f = j as f32;
			let h = high - f * 8.6;
			let foot = vec3(side * (3.76 + 2.53 * f), 0., -37.7 - 1.12 * f);
			let tilt = side * (0.023 + 0.041 * f);
			let rot = if side > 0. { 0. } else { PI };
			cut(
				q,
				foot,
				vec3(3.3, h, 7.7),
				tilt * side,
				rot,
				stone_face([INK, 0x423444, 0x623831, 0x3d3e45, MALACHITE][j]),
			);
			let edge = foot + vec3(0., 0., 3.42);
			let tip = edge + vec3(tilt * h * 0.74, h * 0.74, -0.49);
			q.beam(edge, tip, 0.28, alloy(0xac7040));
			q.beam(edge + Vec3::Z * 0.17, tip + Vec3::Z * 0.17, 0.057, glow(0xffb350));
		}
		for j in 0..4 {
			let p = vec3(side * (4.65 + j as f32 * 1.86), 0., -32. - j as f32 * 0.34);
			cut(
				q,
				p,
				vec3(2.7, 10. + j as f32 * 3.37, 4.38),
				side * 0.19,
				0.,
				stone_face(0x453544),
			);
		}
	}
	// Heavy lintels bind the two banks. The slender slit stays open above
	// the upper walk, with the spillway recessed below its shadow.
	for (y, w) in [(12., 14.), (33., 17.)] {
		q.block(vec3(0., y, -40.), vec3(w, 2.45, 5.), Finish::CollectorPane.tint(0x152435));
		q.block(vec3(0., y - 1.21, -40.), vec3(w, 0.37, 5.65), alloy(0x8e5533));
		q.block(vec3(0., y + 1.26, -40.), vec3(w, 0.26, 5.6), brass(GILT));
	}
	for i in 0..3 {
		let t = i as f32;
		let z = -30. - 2.8 * t;
		let y = t * 2.76;
		let w = 6.86 - 1.14 * t;
		q.block(vec3(0., (y + 2.66) * 0.5, z - 1.45), vec3(w + 0.5, y + 2.66, 2.9), basalt(IRON));
		q.block(vec3(0., y + 2.7, z - 1.44), vec3(w, 0.12, 2.88), Finish::Pool.tint(0x1e6c68));
		fall(q, vec3(0., y, z), w - 0.14);
		for side in [-1., 1.] {
			q.block(
				vec3(side * (w * 0.5 + 0.29), y * 0.5 + 1.52, z - 1.06),
				vec3(0.69, y + 3.04, 4.36),
				alloy(0x895437),
			);
		}
	}
}

// Bronze leaves on a hardwood rail. Their top edges follow the same
// cut as the tall sun screens but leave the water visible between them.
fn rail(q: &mut Quarter, sign: f32) {
	let at = Vec3::Z * 1.45 * sign;
	q.block(at + Vec3::Y * 0.57, vec3(7.48, 0.14, 0.21), alloy(INK));
	q.block(at + Vec3::Y * 1.33, vec3(7.48, 0.091, 0.17), wood(0x784132));
	q.block(at + Vec3::Y * 1.26, vec3(7.45, 0.058, 0.14), brass(0xb78047));
	for j in -3..=3 {
		let p = at + Vec3::X * (j as f32 * 1.19);
		q.batter(p + Vec3::Y * 0.93, vec3(0.13, 0.77, 0.16), 0.62, alloy(0x81523a));
		if j < 3 {
			for k in 0..3 {
				let x = 0.14 + 0.38 * k as f32;
				cut(q, p + vec3(x, 0.59, 0.), vec3(0.17, 0.74, 0.1), 0.17, 0., alloy(0x826242));
			}
		}
	}
	// Split lamp stanchions stand on alternating corners.
	let post = at + Vec3::X * sign * 3.67;
	q.batter(post + Vec3::Y * 0.74, vec3(0.48, 0.81, 0.49), 0.78, basalt(IRON));
	q.block(post + Vec3::Y * 1.18, vec3(0.39, 0.075, 0.42), brass(GILT));
	q.block(post + Vec3::Y * 1.62, vec3(0.13, 0.91, 0.17), glow(EMBER));
	for dir in [-1., 1.] {
		cut(
			q,
			post + vec3(dir * 0.125, 1.21, 0.),
			vec3(0.12, 1.32 + 0.23 * dir, 0.33),
			dir * 0.048,
			0.,
			alloy(0x604537),
		);
	}
}

// The water peels away from each sill in a short arc. A shallow
// sloping apron takes the foam back down to the level of the pool.
fn fall(q: &mut Quarter, base: Vec3, width: f32) {
	let spill = Finish::Spill.tint(0x123f49);
	let mut from = base + vec3(0., 2.69, -0.04);
	for (y, z) in [(2.61, 0.24), (2.36, 0.44), (0.17, 0.69), (0.08, 1.36)] {
		let to = base + vec3(0., y, z);
		let d = to - from;
		q.rot(
			(from + to) * 0.5,
			vec3(width, d.length() + 0.052, 0.154),
			Quat::from_rotation_x(d.z.atan2(d.y)),
			spill,
		);
		from = to;
	}
}

fn balcony(q: &mut Quarter, side: f32, from: f32, to: f32) {
	let y = QUAY + 2. * FLOOR;
	let length = to - from;
	let at = vec3(side * 11.9, y, (to + from) * 0.5);
	q.block(at - Vec3::Y * 0.15, vec3(1.82, 0.3, length + 3.), wood(0x72402b));
	for dir in [-1., 1.] {
		let z = at.z + dir * length * 0.5;
		let start = vec3(side * 12.81, y, z);
		let end = vec3(side * (CENTRE - FACE), y, z);
		q.block(
			start.midpoint(end) - Vec3::Y * 0.15,
			vec3(CENTRE - FACE - 12.81, 0.3, 3.),
			wood(0x72402b),
		);
		for edge in [-1., 1.] {
			let offset = Vec3::Z * edge * 1.5;
			let a = if edge == dir { vec3(side * 10.99, y, z) } else { start };
			halls::guard(q, a + offset, end + offset);
		}
	}
	for j in 0..6 {
		let a = vec3(side * 10.99, y, from - 1.5 + j as f32 * (length + 3.) / 6.);
		halls::guard(q, a, a + Vec3::Z * ((length + 3.) / 6.));
		let b = vec3(side * 12.81, y, from + 1.5 + j as f32 * (length - 3.) / 6.);
		halls::guard(q, b, b + Vec3::Z * ((length - 3.) / 6.));
		q.beam(
			b + vec3(side * 2.61, -2.42, 0.),
			b + vec3(-side * 1.42, -0.21, 0.),
			0.24,
			alloy(0x774b3c),
		);
	}
}

#[cfg(test)]
mod tests;
