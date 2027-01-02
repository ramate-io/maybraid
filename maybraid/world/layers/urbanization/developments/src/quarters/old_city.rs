//! Dusk Chime adapts the compact Old City landings to the bell court,
//! garden crossings and fork selected for this hillside.
use super::*;
use crate::development::old_city_market::lanes;
use bevy_math::vec3 as v;
use hollow::chime::{Pattern, PLAZA, SPLIT};

const FRAME: u32 = wood(0x663723);
const CAP: u32 = brass(0xefa944);
const PINE: u32 = lacquer(0x144948);

impl Quarter {
	pub fn legacy_chime(seed: u32) -> Self {
		let mut q = Self::default();
		market_street(&mut q, seed, false);
		q
	}
}

pub(super) fn build(q: &mut Quarter, seed: u32) {
	market_street(q, seed, true)
}

fn market_street(q: &mut Quarter, seed: u32, inhabited: bool) {
	// An unbuildable market has no views. Keep the other queued sites usable.
	let Some(mut market) = lanes::local(seed) else {
		return;
	};
	let h = SeededHash::new(seed);
	let pattern = Pattern::new(seed);
	if inhabited {
		pattern.arrange(&mut market);
	}
	let plan = inhabited.then(|| hollow::chime::build(q, &market, seed, pattern));
	let bell = if inhabited { pattern.bell } else { 6 };
	let lane = if inhabited { pattern.lane } else { 1 };
	let mut bends = Vec::new();
	let mut covered = Vec::new();
	for (i, node) in market.nodes.iter().enumerate() {
		let shops = &node.buildings;
		let a = node.terrace.building.bounds;
		let level = a.max.y;
		let z = node.position.y;
		let mid = shops[2].center_xz.midpoint(shops[3].center_xz);
		bends.push(v(mid.x, level, z));
		let paving = if i % 2 == 0 { stone(0xbda890) } else { stone(0xcbb599) };
		foundation(q, a.min.x, a.max.x, a.min.z, a.max.z, level, paving);
		for (j, step) in node.terrace.building.steps.iter().enumerate() {
			foundation(
				q,
				step.min.x,
				step.max.x,
				step.min.z,
				step.max.z,
				step.max.y,
				stone(0x877267),
			);
			q.block(
				v((step.min.x + step.max.x) * 0.5, step.max.y - 0.042, step.min.z),
				v(step.max.x - step.min.x, 0.085, 0.071),
				if j % 6 == 0 { CAP } else { 0xd0b997 },
			);
		}
		for (j, wall) in node.terrace.building.retaining_walls.iter().enumerate() {
			let center = Vec3::from((wall.min + wall.max) * 0.5);
			let w = wall.max.x - wall.min.x;
			foundation(
				q,
				wall.min.x,
				wall.max.x,
				wall.min.z,
				wall.max.z,
				wall.max.y,
				stone(0x8b6960),
			);
			let crown = v(center.x, wall.max.y, center.z);
			q.block(crown, v(w + 0.12, 0.125, 2.19), matte(0xefce9f));
			for hand in [-1., 1.] {
				let p = crown + Vec3::X * (w * 0.5 - 0.4) * hand;
				q.cylinder(p + Vec3::Y * 0.23, 0.21, 0.46, PINE);
				q.ball(p + Vec3::Y * 0.56, v(0.20, 0.21, 0.20), glow(0xffb954));
				q.cone(p + Vec3::Y * 0.83, 0.34, 0.06, 0.22, CAP);
			}
			let n = w.floor() as usize;
			for k in 1..n {
				let p = crown + Vec3::X * w * (k as f32 / n as f32 - 0.5);
				let a = h.unit((j * 31 + k + i * 201) as u32);
				q.foliage(
					p + Vec3::Y * 0.25,
					v(0.76, 0.4 + a * 0.35, 0.84),
					Quat::from_rotation_y(a),
					[0x486443, 0x63884b, 0x7f942e][k % 3],
				);
				for side in [-1., 1.] {
					q.ball(
						p + v(a * 0.65 - 0.3, 0.45 + 0.19 * a, side * 0.75),
						v(0.25, 0.20, 0.17),
						matte(if j % 2 == 0 { 0xffab3e } else { 0xdf6351 }),
					);
				}
			}
		}
		for (j, b) in shops.iter().enumerate() {
			let id = (i * 6 + j) as u32;
			let k = SeededHash::new(seed.wrapping_add(3571 * id));
			if inhabited && !pattern.active(id as usize) {
				continue;
			}
			let trade = if inhabited {
				pattern.trade(seed, id as usize)
			} else {
				(id + i as u32 + seed % 4) % 4
			};
			let at = v(b.center_xz.x, b.ground_height, b.center_xz.y);
			if !inhabited {
				q.section(at, b.yaw, |q| {
					let (w, d) = (b.footprint.x, b.footprint.y);
					shop_house(q, k, w, d, trade, j == 2 || j == 3, false);
					shop::fit(q, k, w, d, trade);
				});
			}
			if trade == 2
				&& j == 2 && !(inhabited && pattern.island(id as usize))
				&& !q.views.iter().any(|x| x.name == "kiln")
			{
				q.section(at, b.yaw, |q| {
					q.view("kiln", v(0.22, 1.48, -2.54), v(0., 1.22, 0.49), 1.17);
				});
			}
		}
		// Each pair of shopkeepers strings lamps across its own lane.
		for (lane, pair) in shops.chunks_exact(2).enumerate() {
			let p = pair[0].center_xz.midpoint(pair[1].center_xz);
			if inhabited && lane == 1 && pattern.fork == Some(i) {
				for hand in [-1., 1.] {
					let x = p.x + hand * SPLIT;
					for edge in [-1., 1.] {
						q.block(
							v(x + edge * 1.22, level + 0.01, z),
							v(0.122, 0.024, 6.75),
							glaze(0x394342),
						);
					}
					q.light(v(x, level + 2.57, z), 0xffac5e, 320., 4.);
				}
				let low = bends[i - 1];
				q.view("fork", low + v(0., 1.61, 1.67), v(p.x, level + 1.64, z), 1.39);
				q.view("island", v(p.x - SPLIT, level + 1.5, z), v(p.x, level + 1.26, z), 1.46);
				continue;
			}
			let sign = if (i + lane) % 2 == 0 { 1. } else { -1. };
			let at = v(p.x, level, z + sign * 1.6);
			if inhabited {
				q.section(at, 0., |q| {
					garland(q, i + lane, 1.29);
					for side in [-1., 1.] {
						q.beam(v(side * 1.29, 2.89, 0.), v(side * 1.83, 2.73, 0.), 0.042, FRAME);
					}
				});
			} else {
				q.section(at, sign * 0.13, |q| garland(q, i + lane, 2.));
			}
			if lane == 0 {
				let anchor = v(p.x, level, z);
				if let Some(&prev) = covered.last() {
					if i != bell + 1 {
						feeds(q, prev, anchor, i);
					}
				}
				covered.push(anchor);
			}
			if lane == 1 {
				q.light(at + Vec3::Y * 2.57, 0xffac5e, 510., 5.8);
			}
			for side in [-1., 1.] {
				let x = p.x + side * 1.47;
				q.block(v(x, level + 0.008, z), v(0.115, 0.027, 5.66), glaze(0x394342));
				for k in -2..=2 {
					q.block(v(x, level + 0.024, z + k as f32 * 1.09), v(0.116, 0.018, 0.25), CAP);
				}
			}
		}
		// Pockets of planting occupy the side alleys between the backs of shops.
		for j in [1, 3] {
			if inhabited && pattern.square(i, (j - 1) / 2) {
				let a = shops[j - 1].center_xz.midpoint(shops[j].center_xz);
				let b = shops[j + 1].center_xz.midpoint(shops[j + 2].center_xz);
				public_garden(q, v((a.x + b.x) * 0.5, level, z), h, i + j);
				continue;
			}
			if plan.as_ref().is_some_and(|p| hollow::chime::joined(p, i * 6 + j)) {
				continue;
			}
			let at = shops[j].center_xz.midpoint(shops[j + 1].center_xz);
			garden(q, v(at.x, level, z + 1.68), h.unit((i * 6 + j) as u32), i + j);
		}
		for side in [-1., 1.] {
			if !inhabited
				|| shops.iter().all(|b| b.center_xz.x * side + b.footprint.y * 0.5 < 22.52)
			{
				garden(q, v(side * 24., level, z), h.unit(i as u32 + 50), i);
			}
			q.block(v(side * 25.25, level + 0.48, z), v(0.5, 0.96, 7.8), stone(0x75594d));
			q.block(v(side * 25.25, level + 1., z), v(0.63, 0.14, 7.8), glaze(0x374755));
		}
	}
	let site = &market.nodes[bell];
	let end = site.terrace.building.bounds.max.z;
	let pair = &site.buildings[2 * lane..2 * lane + 2];
	let x = pair[0].center_xz.midpoint(pair[1].center_xz).x.clamp(-15.6, 15.6);
	let top = v(x, bends[bell].y, end + PLAZA * 0.5);
	foundation(q, -25.5, 25.5, end, end + PLAZA, top.y, stone(0xb6a38b));
	q.section(top, 0., |q| {
		if inhabited {
			bell_gate::walkable(q, seed)
		} else {
			bell_gate::build(q, seed)
		}
	});
	q.hollow = plan;
	if inhabited {
		// Use the open side of the bell court, away from the tower and its stairs.
		// At the lower landings the stair walls crowd the inner lane.
		let offset = if bell < 5 { 18. } else { 8. };
		let lane = if top.x > 0. { -offset } else { offset };
		q.public_walk = Some([v(lane, top.y, end + 1.), v(lane, top.y, end + PLAZA - 1.)]);
	}
	if bell == 6 {
		for side in [-1., 1.] {
			for i in 0..4 {
				if inhabited && i == 0 && top.x * side > 0.55 {
					continue;
				}
				garden(
					q,
					v((11. + i as f32 * 3.7) * side, top.y, end + 6. + (i % 2) as f32 * 4.),
					h.unit(67 + i),
					i as usize,
				);
			}
		}
	} else {
		// The other two climbs continue straight through the plaza.
		// Keep a cross street open both in front of and behind the pier.
		for side in [-1., 1.] {
			for i in 0..3 {
				let p = v(23.45 * side, top.y, end + 4. + i as f32 * 3.7);
				if (p.x - top.x).abs() > 10.7 {
					garden(q, p, h.unit(67 + i), i as usize);
				}
			}
			q.block(v(side * 25.25, top.y + 0.42, top.z), v(0.5, 0.84, PLAZA), stone(0x845945));
			for j in [-1., 1.] {
				q.block(
					v(0., top.y + 0.006, top.z + side * 6.99 + j * 0.72),
					v(50., 0.012, 0.064),
					PINE,
				);
			}
		}
		for pair in site.buildings.chunks_exact(2) {
			let at = pair[0].center_xz.midpoint(pair[1].center_xz).x;
			for s in [-1., 1.] {
				q.block(
					v(at + s * 1.28, top.y + 0.011, top.z),
					v(0.11, 0.022, PLAZA),
					glaze(0x394342),
				);
			}
		}
		q.view(
			"court",
			v(-top.x.signum() * 20., top.y + 3.4, top.z - 5.7),
			top + Vec3::Y * 5.,
			1.14,
		);
	}
	q.view("canopy", covered[2] + v(-0.32, 1.52, 0.14), covered[3] + v(0., 3.1, 1.2), 1.18);
	q.view("wire", covered[4] + v(0.07, 1.55, -1.6), covered[5] + v(0., 3.08, 0.), 1.2);
	// Keep the street cameras on the western branch when a new
	// through-shop occupies the old centre line.
	let eye = |i: usize| {
		let dx = if inhabited && pattern.fork == Some(i) { -SPLIT } else { 0. };
		bends[i] + v(dx, 1.63, 0.)
	};
	q.view("climb", eye(1) - Vec3::Z * 2.98, eye(2) + v(0., 0.95, 0.), 1.08);
	q.view("eaves", v(-27., 25., -37.), v(0., 6., 5.), 0.93);
	q.view("turn", eye(4) - Vec3::Z * 2.85, eye(5) + v(0., 1.8, 0.), 1.13);
	q.view("chime", top + v(0., 1.63, -9.15), top + v(0., 9.3, -1.9), 1.48);
	q.view("market-plan", v(0., 79., 8.), v(0., 3., 8.1), 1.17);
	q.view("roofs", v(14., 30., -49.), v(-1., 7., 6.), 0.97);
	q.view("descent", eye(4) + Vec3::Z * 2.1, eye(3) - Vec3::Z * 1.5, 1.08);
}

fn foundation(q: &mut Quarter, x0: f32, x1: f32, z0: f32, z1: f32, y: f32, c: u32) {
	q.block(v((x0 + x1) * 0.5, (y - 6.) * 0.5, (z0 + z1) * 0.5), v(x1 - x0, y + 6., z1 - z0), c);
}

pub(super) fn shop_house(
	q: &mut Quarter,
	h: SeededHash,
	w: f32,
	d: f32,
	trade: u32,
	central: bool,
	occupied: bool,
) {
	let lime = [0xd9c298, 0xd6c8a8, 0xc49469, 0xe6d3b2][trade as usize];
	let trim = [PINE, lacquer(0x8e3026), lacquer(0x304557), lacquer(0x77384a)][trade as usize];
	let roof = [0x29404c, 0x25474a, 0x303440, 0x3e4759][(h.unit(11) * 3.99) as usize];
	let upstairs = h.unit(30) < if central { 0.32 } else { 0.58 };
	timber_front(q, h, w, d, trade, occupied, lime, false);
	let terrace = h.unit(112) < 0.34;
	if !terrace && !upstairs && h.unit(788) < 0.46 {
		wing(q, w, d, 2.82, roof, occupied);
	} else if !terrace && !(occupied && upstairs) {
		q.giwa(Vec3::Y * 2.73, w + 1.49, d + 1.66, 1.48, roof);
	} else if !upstairs {
		roof_deck(q, h, w, d, 2.82, lime);
	}
	if upstairs {
		let high = 5.24 + h.unit(59) * 0.97;
		let w = if occupied { w } else { w - 0.42 };
		let d = if occupied { d } else { d - 0.58 };
		if !occupied {
			q.block(v(0., (high + 2.81) * 0.5, 0.), v(w, high - 2.81, d), lime);
		}
		for side in [-1., 1.] {
			let face = side * (d * 0.5 + if occupied { 0.12 } else { 0. });
			let p = v(w * 0.5 * side, high - 0.83, 0.);
			q.block(p, v(0.11, 1.24, d - 0.09), trim);
			for j in -3..=3 {
				q.block(
					p + v(0., 0., j as f32 * 0.37),
					v(0.14, 1.05, 0.286),
					if j % 2 == 0 { glaze(0x28565a) } else { matte(0xf3c194) },
				);
			}
			for y in [-0.58, 0.22, 0.58] {
				q.block(p + Vec3::Y * y, v(0.22, 0.075, d), FRAME);
			}
			let center = v(0., high - 0.89, face);
			q.block(
				center,
				v(w - 0.24, 1.19, 0.1),
				if h.unit(76) < 0.5 { glaze(0x294849) } else { 0xf2ac62 },
			);
			for j in -5..=5 {
				q.block(
					center + Vec3::X * (j as f32 * (w - 0.3) / 10.),
					v(0.079, 1.36, 0.17),
					FRAME,
				);
			}
			for y in [-0.64, 0.24, 0.64] {
				q.block(center + Vec3::Y * y, v(w, 0.083, 0.18), FRAME);
			}
			q.block(v(0., high - 1.59, face), v(w, 0.15, 0.42), trim);
			for end in [-1., 1.] {
				q.block(v(w * 0.5 * end, (high + 3.) * 0.5, face), v(0.16, high - 3., 0.16), FRAME);
			}
		}
		if terrace {
			roof_deck(q, h, w, d, high, lime);
		} else if h.unit(788) < 0.46 {
			wing(q, w, d, high, roof, occupied);
		} else {
			q.giwa(Vec3::Y * high, w + 1.67, d + 1.59, 1.55, roof);
		}
	}
}

pub(super) fn timber_front(
	q: &mut Quarter,
	h: SeededHash,
	w: f32,
	d: f32,
	trade: u32,
	occupied: bool,
	lime: u32,
	ports: bool,
) {
	let (x, z) = (w * 0.5, d * 0.5);
	let trim = [PINE, lacquer(0x8e3026), lacquer(0x304557), lacquer(0x77384a)][trade as usize];
	let floor = if occupied { 0.034 } else { 0.084 };
	q.block(v(0., floor * 0.5, 0.), v(w, floor, d), wood(0xba7c4c));
	if !occupied {
		q.block(v(0., 2.73, 0.), v(w, 0.18, d), FRAME);
		q.block(v(0., 1.39, z - 0.07), v(w, 2.78, 0.14), lime);
	}
	for s in [-1., 1.] {
		q.block(v(s * (x - 0.07), 1.39, 0.), v(0.14, 2.78, d), lime);
		q.section(v(s * x, 1.48, 0.), -s * FRAC_PI_2, |q| {
			// Round brass-set windows and timber screens on the cross streets.
			q.cylinder(v(1.51, -0.11, -0.105), 0.052, 2.5, brass(0xa67649));
			for y in [-0.81, 0.63] {
				q.cylinder(v(1.51, y, -0.105), 0.081, 0.058, CAP);
			}
			if h.unit(99) > 0.52 {
				q.ball(Vec3::ZERO, v(0.79, 0.79, 0.064), glaze(0x355255));
				q.torus(Vec3::ZERO, 0.8, 0.107, Quat::from_rotation_x(FRAC_PI_2), trim);
				q.torus(-Vec3::Z * 0.087, 0.782, 0.024, Quat::from_rotation_x(FRAC_PI_2), CAP);
				for i in 0..9 {
					let turn = Quat::from_rotation_z(i as f32 * TAU / 9.);
					q.arc(
						-Vec3::Z * 0.1,
						v(0.91, 0.91, 0.056),
						turn,
						if i % 3 == 0 { 32 } else { 15 },
						87,
						brass(0xbd9257),
					);
				}
				for j in -2..=2 {
					let t = j as f32 * 0.28;
					q.block(v(t, 0., -0.076), v(0.047, 2. * (0.56 - t * t).sqrt(), 0.04), FRAME);
				}
			} else {
				q.block(
					Vec3::ZERO,
					v(2.35, 1.14, 0.13),
					if trade == 0 { glaze(0x204246) } else { matte(0xf1af68) },
				);
				for j in -6..=6 {
					q.block(v(j as f32 * 0.19, 0., -0.088), v(0.046, 1.15, 0.06), FRAME);
				}
				for y in [-0.55, 0.32, 0.55] {
					q.block(v(0., y, -0.09), v(2.44, 0.075, 0.08), trim);
				}
			}
			q.block(v(0., -0.84, -0.12), v(2.5, 0.12, 0.36), FRAME);
			for j in -3..=3 {
				let t = j as f32;
				let nn = h.unit((j + 4) as u32);
				let root = v(t * 0.31, -0.78, -0.26);
				q.foliage(
					root + v(0., 0.085, -0.096),
					v(0.267, 0.19 + nn * 0.087, 0.245),
					Quat::from_rotation_z(t),
					0x426448,
				);
				for j in [-1., 1.] {
					let tilt = Quat::from_rotation_z(t * 1.73 + j * 0.68)
						* Quat::from_rotation_x(-0.72 - nn);
					let reach = 0.28 + nn * 0.27;
					q.foliage(
						root + tilt * Vec3::Y * reach * 0.74,
						v(0.136, reach, 0.097),
						tilt,
						if j > 0. { 0x89934d } else { 0x456043 },
					);
				}
				if nn > 0.3 {
					q.foliage(
						root + v(0., -0.13, -0.236),
						v(0.138, 0.36 * nn, 0.13),
						Quat::from_rotation_z(t * 0.12),
						0x769861,
					);
					q.blade(
						root + v(0., 0.11, -0.16),
						v(0.048, 0.12, 0.03),
						Quat::from_rotation_z(nn),
						matte(0xca7850),
					);
				}
			}
		});
		let panel = x - 1.35;
		q.block(v(s * (x - panel * 0.5), 1.32, -z + 0.07), v(panel, 2.64, 0.14), lime);
		for offset in [-z, z] {
			q.cylinder(v(x * s, 1.41, offset), 0.123, 2.82, FRAME);
			q.cylinder(v(x * s, 0.15, offset), 0.184, 0.3, stone(0x68605b));
			q.block(v(x * s, 2.62, offset), v(0.36, 0.17, 0.72), trim);
		}
		q.block(v(1.35 * s, 1.31, -z - 0.04), v(0.13, 2.62, 0.17), FRAME);
		if ports {
			let r = (panel * 0.41).min(0.53);
			let c = v(s * (x - panel * 0.5), 1.47, -z - 0.034);
			q.ball(c, v(r, r, 0.054), glaze(0x1a4650));
			port(q, c, r);
			for y in [0.78, 2.16] {
				q.block(c.with_y(y), v(panel, 0.061, 0.138), alloy(0x6d7981));
			}
		} else {
			q.block(
				v((x - 0.5 * panel) * s, 1.46, -z - 0.025),
				v(panel * 0.79, 1.43, 0.06),
				if trade == 0 { glaze(0x334544) } else { 0xffc87c },
			);
			for j in -2..=2 {
				q.block(
					v((x - 0.5 * panel + j as f32 * 0.17 * panel) * s, 1.46, -z - 0.073),
					v(0.043, 1.51, 0.06),
					FRAME,
				);
			}
			for y in [0.72, 1.12, 1.85, 2.19] {
				q.block(
					v((x - 0.5 * panel) * s, y, -z - 0.08),
					v(panel * 0.79, 0.053, 0.055),
					FRAME,
				);
			}
		}
		for y in [0.34, 2.45] {
			q.block(v(s * x, y, 0.), v(0.12, 0.12, d), FRAME);
		}
		// Alcove pots beside the door posts.
		q.cone(v(s * (x - 0.24), 0.25, -z - 0.32), 0.15, 0.235, 0.49, glaze(0x407472));
		for j in -3..=3 {
			q.foliage(
				v(s * (x - 0.24) + j as f32 * 0.087, 0.66, -z - 0.32),
				v(0.164, 0.44, 0.19),
				Quat::from_rotation_z(-0.39 * j as f32),
				[0x547d52, 0x87a459, 0x3c6950][(j + 3) as usize % 3],
			);
		}
	}
	q.block(v(0., 2.53, -z), v(w, 0.37, 0.34), trim);
	q.block(v(0., 2.41, -z - 0.18), v(w, 0.041, 0.052), CAP);
	q.block(v(0., 2.76, -z - if occupied { 0.15 } else { 0. }), v(w + 0.66, 0.22, 0.47), FRAME);
}

// A deep rolled lip with an interrupted enamel sun shield. All faces
// point along local -Z so the same collar fits the shop and the loft.
pub(super) fn port(q: &mut Quarter, c: Vec3, r: f32) {
	let face = Quat::from_rotation_x(FRAC_PI_2);
	q.arc(c, v(r, r, 0.154), Quat::IDENTITY, 360, 80, alloy(0x47515b));
	q.torus(c - Vec3::Z * 0.079, 0.94 * r, r * 0.061, face, alloy(0xb2c7cc));
	q.torus(c - Vec3::Z * 0.084, 0.8 * r, r * 0.022, face, brass(0xe7ae6c));
	q.arc(
		c - Vec3::Z * 0.119,
		v(r * 1.048, r * 1.048, 0.116),
		Quat::from_rotation_z(0.44),
		133,
		89,
		glaze(0x347c82),
	);
	q.block(c - v(0., 0.28 * r, 0.062), v(1.65 * r, 0.043, 0.064), alloy(0x8c9b9e));
}

pub(super) fn garland(q: &mut Quarter, row: usize, reach: f32) {
	let at = |i: i32| {
		let x = i as f32 / 4.;
		v(x * reach, 2.52 + 0.37 * x * x, 0.)
	};
	for i in -4..4 {
		q.beam(at(i), at(i + 1), 0.029, FRAME);
	}
	for i in [-2, 0, 2] {
		let p = at(i) - Vec3::Y * 0.196;
		q.cylinder(p, 0.101, 0.455, brass(0x8b4e25));
		q.ball(
			p,
			v(0.186, 0.209, 0.186),
			glow(if (row % 2 == 0) == (i == 0) { 0xfe5824 } else { 0xffb649 }),
		);
		q.torus(p, 0.185, 0.011, Quat::IDENTITY, lacquer(0xa02b15));
	}
}

fn garden(q: &mut Quarter, at: Vec3, a: f32, id: usize) {
	q.cone(at + Vec3::Y * 0.22, 0.62 + a * 0.14, 0.91, 0.44, stone(0x995c46));
	if id % 4 == 0 {
		q.saplings.push(q.point(at + Vec3::Y * 0.43));
	} else {
		q.trees.push(q.point(at + Vec3::Y * 0.43));
	}
}

/// One pole at each gutter, with an open shade over every other flight.
fn feeds(q: &mut Quarter, a: Vec3, b: Vec3, row: usize) {
	let metal = alloy(0x39323a);
	let insulator = glaze(0x6faf99);
	let mast = |p: Vec3, hand: f32, sign: f32| p + v(hand * 1.61, 4.52, sign * 2.88);
	for side in [-1., 1.] {
		let start = mast(a, side, 1.);
		let end = mast(b, side, -1.);
		for p in [start, end] {
			q.cylinder(p - Vec3::Y * 0.91, 0.044, 1.82, metal);
			q.block(p - Vec3::Y * 0.35, v(0.46, 0.07, 0.09), metal);
			q.cylinder(p, 0.076, 0.22, insulator);
		}
		for j in 0..3 {
			let t = j as f32;
			let cord = |i: i32| {
				let u = i as f32 / 10.;
				start.lerp(end, u)
					+ v(-side * t * 0.092, -t * 0.136 - (0.37 + t * 0.27) * 4. * u * (1. - u), 0.)
			};
			for i in 0..10 {
				q.beam(cord(i), cord(i + 1), 0.032, metal);
			}
		}
	}
	if row % 3 == 1 {
		return;
	}
	let rise = b.y - a.y;
	let run = b.z - a.z - 5.76;
	for sign in [-1., 1.] {
		let pt = |t: f32| a.lerp(b, t) + v(sign * 1.72, 4.32, 2.88 * (1. - 2. * t));
		q.beam(pt(0.), pt(1.), 0.11, brass(0x99552f));
	}
	for i in 0..20 {
		let t = i as f32 / 19.;
		let pt = a.lerp(b, t) + v(0., 4.32, (1. - 2. * t) * 2.88);
		q.rot(pt, v(3.6, 0.065, 0.133), Quat::from_rotation_x(-rise.atan2(run)), wood(0xbd7843));
	}
	let base = a.midpoint(b) + Vec3::Y * 4.32;
	q.cylinder(base - Vec3::Y * 0.36, 0.044, 0.72, metal);
	let p = base - Vec3::Y * 0.8;
	q.cone(p, 0.29, 0.05, 0.48, brass(0xd78d43));
	q.ball(p - Vec3::Y * 0.32, v(0.262, 0.27, 0.262), glow(0xffc75e));
	q.torus(p - Vec3::Y * 0.23, 0.31, 0.036, Quat::IDENTITY, CAP);
	q.cone(p - Vec3::Y * 0.68, 0.04, 0.19, 0.36, brass(0xd78d43));
	q.light(p - Vec3::Y * 0.5, 0xffb967, 640., 6.);
}

// Walled drying terraces with a red clay frieze, projecting joists
// and a small wind scoop. Leave the corner of each parapet open.
pub(super) fn roof_deck(q: &mut Quarter, h: SeededHash, w: f32, d: f32, y: f32, lime: u32) {
	let rim = tile(0x863928);
	q.block(v(0., y, 0.), v(w + 0.51, 0.32, d + 0.51), rim);
	q.block(v(0., y + 0.18, 0.), v(w + 0.64, 0.13, d + 0.64), stone(0xab9277));
	for side in [-1., 1.] {
		for (width, depth, angle) in [(w, d, 0.), (d, w, FRAC_PI_2)] {
			q.section(Vec3::Y * y, angle, |q| {
				let wall = v(0., 0.46, depth * 0.5 * side);
				q.block(wall, v(width, 0.48, 0.24), lime);
				q.block(wall + Vec3::Y * 0.26, v(width + 0.21, 0.10, 0.31), stone(0xb89677));
				for i in -4..=4 {
					let p = wall + v(i as f32 * width / 10., -0.63, 0.);
					q.block(p, v(0.14, 0.19, 0.84), FRAME);
				}
			});
		}
	}
	let x = w * 0.5 - 0.83;
	let z = d * 0.5 - 0.89;
	let height = 1.18 + h.unit(76);
	q.block(v(x, y + height * 0.5, z), v(0.92, height, 0.94), lime);
	q.block(v(x, y + height, z), v(0.86, 0.42, 0.89), wood(0x3a2822));
	for s in [-1., 1.] {
		q.block(v(x + s * 0.42, y + height, z), v(0.13, 0.45, 0.93), lime);
	}
	q.block(v(x, y + height + 0.24, z), v(1.13, 0.16, 1.16), rim);
}

// A single upswept metal leaf over the flat weather deck. Its edge ribs
// follow the same sinusoidal droop and narrowing as the tensioned skin.
fn wing(q: &mut Quarter, w: f32, d: f32, y: f32, tint: u32, occupied: bool) {
	// A shorter opposing leaf gutters into the long one. Their
	// separated tips leave a clerestory slit seen from the lane.
	// At a diagonal corner both eaves can meet the next house.
	// Keep the raised tips inside the planner's 31 cm lot margin.
	let reach = w + if occupied { 0.50 } else { 1.51 };
	let depth = d + if occupied { 0.50 } else { 1.66 };
	let rib = |i: usize, s: f32| {
		let t = i as f32 / 8.;
		let sag = (PI * t).sin();
		v((t - 0.5) * reach, y + 0.18 + 1.96 * t - 0.54 * sag, s * 0.5 * depth * (1. - 0.13 * sag))
	};
	q.arc_sail(rib(0, 0.), rib(8, 0.), depth, 0.54, brass(tint));
	for s in [-1., 1.] {
		for i in 0..8 {
			q.beam(rib(i, s), rib(i + 1, s), 0.106, FRAME);
		}
		q.beam(v(w * 0.41, y, s * d * 0.48), rib(7, s), 0.123, FRAME);
		q.beam(v(w * 0.41, y, s * d * 0.48), rib(5, s), 0.09, CAP);
		q.beam(v(-w * 0.44, y, s * d * 0.48), rib(1, s), 0.12, FRAME);
	}
	q.beam(rib(8, -1.), rib(8, 1.), 0.128, CAP);
	let tip = v(-reach * 0.45, y + 1.52, 0.);
	let root = rib(4, 0.) + Vec3::Y * 0.11;
	q.arc_sail(tip, root, depth * 0.78, 0.33, alloy(0x467674));
	for s in [-1., 1.] {
		let peak = tip + Vec3::Z * depth * 0.39 * s;
		q.beam(peak, rib(1, s), 0.089, FRAME);
		q.beam(peak, root + Vec3::Z * depth * 0.39 * s, 0.083, CAP);
	}
	q.beam(tip - Vec3::Z * depth * 0.39, tip + Vec3::Z * depth * 0.39, 0.117, FRAME);
}

// Two surrendered shop plots become one public crossing. A low masonry
// seat faces a row of trees, with a clear walk between the two streets.
fn public_garden(q: &mut Quarter, at: Vec3, k: SeededHash, id: usize) {
	q.section(at, 0., |q| {
		q.block(v(0., 0.011, 0.), v(11.7, 0.022, 6.52), Finish::StreetFlags.tint(0xbc926d));
		let s = if k.unit(1500 + id as u32) < 0.5 { -1. } else { 1. };
		for side in [-1., 1.] {
			q.block(v(0., 0.026, 1.09 * side), v(11.7, 0.012, 0.096), glaze(0x355352));
			for i in -2..=2 {
				q.block(v(2.3 * i as f32, 0.034, 1.09 * side), v(0.28, 0.017, 0.1), CAP);
			}
		}
		for j in -1..=1 {
			let x = j as f32 * 3.72;
			garden(q, v(x, 0.02, s * 2.25), k.unit(1812 + (j + 1) as u32), id);
			let seat = v(x, 0.2, -s * 2.1);
			q.batter(seat, v(3.29, 0.38, 0.87), 0.94, stone(0xa57d61));
			for t in -1..=1 {
				q.block(seat + v(0., 0.22, t as f32 * 0.24), v(3.25, 0.09, 0.22), wood(0x854428));
			}
			for hand in [-1., 1.] {
				q.block(seat + v(hand * 1.34, 0.49, -s * 0.37), v(0.098, 0.62, 0.082), FRAME);
			}
			q.block(seat + v(0., 0.71, -s * 0.37), v(3.15, 0.18, 0.072), FRAME);
		}
		if !q.views.iter().any(|a| a.name == "orchard") {
			q.view("orchard", v(-6.41, 1.58, 0.), v(1., 1.26, 0.), 1.47);
		}
	});
}
