//! Houses over the market. The four building traditions share the clear bay
//! at street level. Their upper walls, roof lines and water systems differ.

use super::*;
use bevy_math::vec3 as v;

const OAK: u32 = wood(0x553828);
const BRONZE: u32 = brass(0xa87943);
const GLASS: u32 = glaze(0x263e47);
const VERDIGRIS: u32 = alloy(0x3b726e);
const CHALK: u32 = 0xe4d3af;
pub(super) const EAVES: f32 = 2.82;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Style {
	Rain,
	Clock,
	Canal,
	Ridge,
}
pub(super) const STYLES: [Style; 3] = [Style::Rain, Style::Clock, Style::Canal];

impl Style {
	pub(super) fn wall(self, h: SeededHash, trade: u32) -> u32 {
		let tone = (h.unit(431) * 3.99) as usize;
		match self {
			Style::Ridge => [0xd9c298, 0xd6c8a8, 0xc49469, 0xe6d3b2][trade as usize],
			Style::Rain => [0xbd7f50, 0xac6841, 0xd59262, 0xc58c58][tone],
			Style::Clock => [0xd4c1a3, 0xe1ceb0, 0xcfb899, 0xe0d4ba][tone],
			Style::Canal => [0xc9cabc, 0xb4c5bd, 0xc6b9ab, 0xb0b7ae][tone],
		}
	}

	// A pair of quay jambs is fitted together. Keep the decision independent
	// of the house plan, trade and number of lofts.
	pub(super) fn banded(h: SeededHash) -> bool {
		h.unit(891) < 0.67
	}

	// Keep the original district boundaries, exceptions and stable lot order.
	pub(super) fn at(k: SeededHash, id: usize, x: f32, z: f32) -> Self {
		if k.unit(515) < 0.17 {
			return Self::Ridge;
		}
		let district = if z < -8. {
			Self::Canal
		} else if x < 0. {
			Self::Rain
		} else {
			Self::Clock
		};
		if k.unit(516) < 0.3 {
			STYLES[(district as usize + 1 + id % 2) % STYLES.len()]
		} else {
			district
		}
	}

	// Number of habitable lofts and height of each. Short catchments
	// are storage over a shop. They keep their original parapet level.
	pub(super) fn lofts(self, h: SeededHash) -> (u8, f32) {
		match self {
			Self::Rain => {
				let rise = 1.33 + 3.42 * h.unit(448);
				if rise >= 4.44 {
					(2, rise * 0.5)
				} else {
					(u8::from(rise >= 2.2), rise)
				}
			}
			Self::Clock => (
				if h.unit(466) < 0.18 {
					0
				} else if h.unit(445) < 0.62 {
					1
				} else {
					2
				},
				2.23 + h.unit(487) * 0.17,
			),
			Self::Canal => (if h.unit(470) < 0.55 { 1 } else { 2 }, 2.545 + h.unit(453) * 0.357),
			Self::Ridge => (
				u8::from(h.unit(30) < if h.unit(28) < 0.4 { 0.32 } else { 0.58 }),
				5.24 + h.unit(59) * 0.97 - EAVES,
			),
		}
	}
}

pub(super) fn build(
	q: &mut Quarter,
	h: SeededHash,
	w: f32,
	d: f32,
	trade: u32,
	style: Style,
	occupied: bool,
) {
	build_lofts(q, h, w, d, trade, style, occupied, style.lofts(h));
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_lofts(
	q: &mut Quarter,
	h: SeededHash,
	w: f32,
	d: f32,
	trade: u32,
	style: Style,
	occupied: bool,
	lofts: (u8, f32),
) {
	if style == Style::Ridge {
		old_city::shop_house(q, h, w, d, trade, h.unit(28) < 0.4, occupied);
		return;
	}
	let wall = style.wall(h, trade);
	let facing = if occupied { Finish::WornLime.tint(wall) } else { wall };
	let dye = [0x315a4e, 0x903f2b, 0x28425a, 0x754347][trade as usize];
	let front = -d * 0.5;
	// Floor and soffit levels match the freestanding fit in shop.rs.
	let floor = if occupied { 0.034 } else { 0.084 };
	q.block(v(0., floor * 0.5, 0.), v(w, floor, d), wood(0xa7744d));
	if !occupied {
		q.block(v(0., 2.73, 0.), v(w, 0.18, d), OAK);
		q.block(v(0., 1.32, -front - 0.07), v(w, 2.64, 0.14), wall);
	}
	q.block(
		v(0., 2.49, front + 0.01),
		v(w, 0.3, 0.27),
		if style == Style::Rain { OAK } else { lacquer(dye) },
	);
	for s in [-1., 1.] {
		let shoulder = (w - 2.70) * 0.5;
		q.block(v((w - 0.14) * s * 0.5, 1.32, 0.), v(0.14, 2.64, d), facing);
		q.block(
			v(s * (1.35 + shoulder * 0.5), 1.17, front + 0.07),
			v(shoulder, 2.34, 0.14),
			facing,
		);
		q.block(
			v(s * 1.396, 1.21, front - 0.024),
			v(0.108, 2.42, 0.19),
			if style == Style::Canal { VERDIGRIS } else { OAK },
		);
	}
	match style {
		Style::Ridge => unreachable!(),
		Style::Rain => cistern(q, h, w, d, facing, dye, occupied),
		Style::Clock => clockhouse(q, h, w, d, wall, dye, occupied, lofts),
		Style::Canal => canal(q, h, w, d, wall, dye, occupied, lofts),
	}
}

// A parapet interrupts the wind over the catchment roof. Paired lengths of
// exposed hardwood (toron) double as scaffolding for annual re-plastering.
fn cistern(q: &mut Quarter, h: SeededHash, w: f32, d: f32, wall: u32, dye: u32, occupied: bool) {
	let rise = 1.33 + 3.42 * h.unit(448);
	let roof = EAVES + rise;
	let taper = 0.85 + 0.077 * h.unit(449);
	let lip = 0.5 * d * taper;
	let clay = if h.unit(420) < 0.6 { 0x9a5635 } else { 0xb27147 };
	if !occupied || rise < 2.2 {
		q.batter(v(0., EAVES + rise * 0.5, 0.), v(w, rise, d), taper, wall);
	}
	// Deep, battered piers. One street pier rises to shelter a small
	// collection drum, capped with the guild's glazed rain bead.
	let high = if h.unit(424) < 0.5 { -1. } else { 1. };
	for side in [-1., 1.] {
		for face in [-1., 1.] {
			let x = side * (0.5 * w - 0.355);
			let z = face * (0.5 * d - 0.31);
			let extra = if face < 0. && side == high { 0.94 + h.unit(461) * 0.57 } else { 0.24 };
			let ht = roof + extra;
			if occupied {
				// Keep the rounded outside faces but return the pier around the
				// corner so the room can use the space behind it.
				q.batter(v(x, ht * 0.5, face * (d * 0.5 + 0.045)), v(0.96, ht, 0.245), 0.59, wall);
				q.batter(v(side * (w * 0.5 + 0.02), ht * 0.5, z), v(0.22, ht, 0.98), 0.59, wall);
				q.batter(v(x, ht - 0.29, z), v(0.67, 0.42, 0.67), 0.97, wall);
			} else {
				q.batter(v(x, ht * 0.5, z), v(0.96, ht, 0.98), 0.59, wall);
			}
			q.batter(v(x, ht - 0.08, z), v(0.71, 0.23, 0.71), 0.92, clay);
			q.blade(
				v(x, ht + 0.46, z),
				v(0.31, 0.72, 0.314),
				Quat::from_rotation_z(0.21 * side),
				if h.unit(769) < 0.5 { clay } else { wall },
			);
			q.rot(
				v(x, ht + 0.33, z - 0.288),
				v(0.14, 0.24, 0.062),
				Quat::from_rotation_z(0.39),
				glaze(dye),
			);
			if extra > 0.8 {
				for dx in [-0.14, 0.14] {
					q.block(v(x + dx, ht - 0.55, z - 0.346), v(0.108, 0.41, 0.092), OAK);
				}
				q.cone(v(x, ht + 0.13, z), 0.141, 0.042, 1.34, OAK);
			}
		}
		// Return the parapet along both party walls.
		q.batter(
			v(side * (w * taper * 0.5 - 0.13), roof + 0.13, 0.),
			v(0.31, 0.36, d * taper),
			0.96,
			wall,
		);
		for z in [-lip, lip] {
			let x = side * w * taper * 0.238;
			q.batter(v(x, roof + 0.116, z), v(w * taper * 0.51, 0.37, 0.39), 0.93, wall);
		}
		// A narrow shaded vent in the ground-floor jamb.
		let x = side * (1.37 + w * 0.044);
		q.block(v(x, 1.54, -d * 0.5 - 0.035), v(0.179, 0.77, 0.084), matte(0x3e3028));
		q.batter(v(x, 1.11, -d * 0.5 - 0.074), v(0.276, 0.101, 0.219), 0.89, clay);
		for j in -1..=1 {
			let z = j as f32 * d * 0.235;
			q.block(v(side * w * 0.5, 1.56, z), v(0.083, 1.06, 0.36), OAK);
			q.batter(v(side * w * 0.5, 2.12, z), v(0.41, 0.18, 0.56), 0.84, clay);
			q.beam(
				v(side * (w * 0.5 - 0.12), 2.52, z),
				v(side * (w * 0.5 + 0.26), 2.54, z),
				0.112,
				OAK,
			);
		}
	}
	let crests = if w > 5.6 { 7 } else { 5 };
	for i in 0..crests {
		let x = (i as f32 / (crests - 1) as f32 - 0.5) * w * taper * 0.82;
		let ht = 0.33 + 0.18 * h.unit(680 + i);
		q.cone(v(x, roof + 0.29 + ht * 0.5, -lip), 0.21, 0.058, ht, wall);
		q.ball(v(x, roof + 0.29 + ht, -lip), Vec3::splat(0.068), wall);
	}
	for k in 0..2 {
		let y = if k == 0 { 2.68 } else { roof - 0.13 };
		let z = if k == 0 { -d * 0.5 } else { -lip };
		for i in -3..=3 {
			let x = i as f32 * (w - 1.52) / 6.;
			for j in [0., 0.159] {
				let end = z - 0.247 - h.unit((i + 3) as u32 + 80 * k) * 0.174;
				q.beam(v(x, y - j, z + 0.16), v(x, y - j + 0.021, end), 0.101, wood(0x4d3022));
			}
		}
	}
	let mid = EAVES + rise * 0.49;
	let face = if occupied && rise >= 2.2 { -d * 0.5 } else { -0.25 * d * (1. + taper) };
	let opening = (rise - 0.58).clamp(0.46, 1.08);
	for i in -1..=1 {
		let x = i as f32 * (w - 1.83) * 0.32;
		let pitch = if occupied && rise >= 2.2 {
			Quat::IDENTITY
		} else {
			Quat::from_rotation_x(((1. - taper) * d * 0.5 / rise).atan())
		};
		q.rot(v(x, mid, face - 0.025), v(0.458, opening, 0.132), pitch, matte(0x33201a));
		q.rot(v(x, mid, face - 0.107), v(0.07, opening, 0.06), pitch, OAK);
		q.batter(
			v(
				x,
				mid + opening * 0.5,
				if occupied && rise >= 2.2 {
					face - 0.215
				} else {
					face + opening * (1. - taper) * d * 0.25 / rise - 0.087
				},
			),
			v(0.686, 0.122, 0.42),
			0.89,
			clay,
		);
	}
	let x = high * (w * 0.5 - 0.36);
	q.cone(v(x, 0.428, -d * 0.5 - 0.32), 0.204, 0.145, 0.826, glaze(0x754636));
	q.torus(v(x, 0.84, -d * 0.5 - 0.32), 0.156, 0.027, Quat::IDENTITY, BRONZE);
}

// Clockwrights keep north light in the loft. Copper seams follow the curve
// of the zinc roof and a dogleg flue bends clear of the ridge.
#[allow(clippy::too_many_arguments)]
fn clockhouse(
	q: &mut Quarter,
	h: SeededHash,
	w: f32,
	d: f32,
	wall: u32,
	dye: u32,
	occupied: bool,
	(count, story): (u8, f32),
) {
	let rust = alloy(0x915039);
	let slate = alloy(if h.unit(434) > 0.5 { 0x414652 } else { 0x365055 });
	let iron = alloy(0x38363a);
	let front = -0.5 * d;

	let floors = u32::from(count);
	let roof = EAVES + floors as f32 * story;
	let lift = 1.41 + h.unit(486) * 0.445;
	if floors > 0 && !occupied {
		q.block(v(0., (roof + EAVES) * 0.5, 0.), v(w, roof - EAVES, d), wall);
	}
	for side in [-1., 1.] {
		let x = side * (w * 0.5 - 0.118);
		q.block(v(x, roof * 0.5, front), v(0.224, roof, 0.224), rust);
		q.block(v(x, 0.31, front - 0.024), v(0.284, 0.62, 0.276), stone(0x847166));
		let p = v(side * (w + 2.7) * 0.25, 1.41, front - 0.049);
		let a = (w - 2.7) * 0.31;
		q.block(p, v(a, 1.22, 0.086), GLASS);
		q.block(p, v(0.051, 1.28, 0.133), rust);
		q.block(p + v(0., 0.262, -0.043), v(a, 0.054, 0.076), OAK);
		q.block(p - v(0., 0.64, 0.053), v(a + 0.172, 0.105, 0.319), stone(0x936a58));
		q.block(v(x, roof - 0.1, 0.), v(0.469, 0.26, d + 0.48), iron);
		for k in 0..=floors {
			let p = v(side * w * 0.5, 1.5 + story * k as f32, 0.);
			q.block(p, v(0.119, 1.218, d * 0.529), GLASS);
			for f in [-1., 1.] {
				q.block(p + Vec3::Z * (d * f * 0.093), v(0.182, 1.24, 0.065), rust);
			}
			q.block(p - Vec3::Y * 0.646, v(0.284, 0.121, d * 0.55), wall);
		}
	}
	for j in 0..floors {
		let y = EAVES + j as f32 * story;
		q.block(
			v(0., y - 0.082, front - if occupied { 0.18 } else { 0. }),
			v(w + 0.18, 0.188, 0.54),
			stone(0x988471),
		);
		for i in -1..=1 {
			let p = v(i as f32 * w * 0.299, y + story * 0.5, front - 0.046);
			let frame = w * 0.193;
			q.block(p, v(frame + 0.153, 1.61, 0.132), lacquer(dye));
			q.block(
				p - Vec3::Z * 0.078,
				v(frame, 1.43, 0.051),
				if h.unit((i + 4) as u32 + 31 * j) < 0.4 { matte(0xeabb76) } else { GLASS },
			);
			q.block(p - Vec3::Z * 0.121, v(0.057, 1.51, 0.046), CHALK);
			q.block(p + v(0., 0.18, -0.12), v(frame, 0.066, 0.056), CHALK);
			q.block(p - v(0., 0.81, 0.06), v(frame + 0.294, 0.13, 0.354), wall);
			q.vault(p + v(0., 0.81, -0.074), v(frame + 0.168, 0.206, 0.44), rust);
		}
	}
	// Deep workshops can afford a clerestory between two parallel bays.
	// The narrow gutter in the centre drains towards the street.
	if d >= 5.4 && h.unit(831) < 0.46 {
		for sign in [-1., 1.] {
			let at = v(sign * w * 0.25, roof, 0.);
			let c = if h.unit(832) < 0.55 { tile(0xb15f34) } else { alloy(0x316864) };
			q.vault(at, v(w * 0.5 + 0.27, lift * 0.83, d + 0.56), c);
			for z in [-d * 0.48, 0., d * 0.48] {
				q.vault(at + Vec3::Z * z, v(w * 0.5 + 0.33, lift * 0.83 + 0.042, 0.09), iron);
			}
		}
		q.block(v(0., roof + 0.51, 0.), v(1.35, 1.27, d + 0.17), GLASS);
		q.vault(v(0., roof + 1.13, 0.), v(1.56, 0.32, d + 0.26), rust);
	} else {
		q.vault(Vec3::Y * roof, v(w + 0.45, lift, d + 0.57), slate);
		for i in -2..=2 {
			q.vault(v(0., roof, i as f32 * d * 0.258), v(w + 0.526, lift + 0.057, 0.081), rust);
		}
		q.vault(v(0., roof, front - 0.296), v(w - 0.13, lift - 0.08, 0.058), wall);
		let dial = v(0., roof + 0.543, front - 0.362);
		sector_clock(q, h, dial, iron);
	}
	let hand = if h.unit(449) < 0.5 { -1. } else { 1. };
	let flue = v(hand * w * 0.35, roof, d * 0.237);
	let ht = lift + 0.27 + h.unit(502) * 0.22;
	q.batter(flue + Vec3::Y * 0.91, v(0.823, 2.16, 0.898), 0.84, stone(0x97543a));
	q.cylinder(flue + Vec3::Y * (ht * 0.5), 0.227, ht, rust);
	let elbow = flue + Vec3::Y * ht;
	let cap = elbow + v(-0.375 * hand, 0.367, 0.);
	q.beam(elbow, cap, 0.354, rust);
	q.torus(elbow, 0.225, 0.037, Quat::IDENTITY, iron);
	q.cylinder(cap + Vec3::Y * 0.131, 0.214, 0.389, iron);
	q.cone(cap + Vec3::Y * 0.409, 0.346, 0.047, 0.226, rust);
	q.cylinder(v(-hand * w * 0.431, roof * 0.5, front - 0.185), 0.082, roof, rust);
}

// A canal pilot's oriel is made of three overlapping panes set in a
// six-sided pressure frame. The outer panes cant back towards the wall.
fn port(q: &mut Quarter, r: f32, glass: u32, metal: u32) {
	let radial = |i: usize| {
		let a = TAU * i as f32 / 6.;
		v(a.cos(), a.sin(), 0.) * r
	};
	for i in 0..3 {
		q.rot(
			Vec3::Z * (0.009 * i as f32),
			v(r, r * 3_f32.sqrt(), 0.113),
			Quat::from_rotation_z(i as f32 * PI / 3.),
			glass,
		);
	}
	for i in 0..6 {
		q.beam(radial(i), radial(i + 1), 0.104, metal);
	}
}

#[allow(clippy::too_many_arguments)]
fn canal(
	q: &mut Quarter,
	h: SeededHash,
	w: f32,
	d: f32,
	wall: u32,
	dye: u32,
	occupied: bool,
	(count, step): (u8, f32),
) {
	let stories = u32::from(count);
	let roof = EAVES + stories as f32 * step;
	let front = -d * 0.5;
	let hull = alloy(if h.unit(459) < 0.5 { 0x253d43 } else { 0x425b65 });
	let metal = alloy(if h.unit(451) < 0.5 { 0x3c7c75 } else { 0x618481 });
	if !occupied {
		q.block(v(0., (roof + EAVES) * 0.5, 0.), v(w - 0.14, roof - EAVES, d - 0.17), wall);
	}
	let shaft = if occupied && Style::banded(h) { Finish::BandedAlloy.tint(metal) } else { metal };
	// Ribbed bronze services recessed in the jambs, facing the quay.
	for hand in [-1., 1.] {
		let x = hand * (w * 0.5 - 0.27);
		let p = v(x, 0., front - 0.112);
		q.cylinder(p + Vec3::Y * 1.32, 0.125, 2.64, shaft);
		for i in 0..3 {
			q.torus(p + Vec3::Y * (0.268 + i as f32 * 0.118), 0.139, 0.034, Quat::IDENTITY, BRONZE);
		}
		let jamb = v(hand * (w * 0.25 + 0.596), 1.498, front - 0.053);
		q.ball(jamb, v(0.281, 0.594, 0.086), glaze(0x395962));
		q.block(jamb, v(0.05, 1.235, 0.209), BRONZE);
		let side = v((w * 0.5 - 0.039) * hand, 0., 0.);
		for i in 0..=stories {
			let center = side + Vec3::Y * (1.599 + step * i as f32);
			q.block(center, v(0.164, 1.156, d * 0.74), GLASS);
			q.block(center - Vec3::Y * 0.58, v(0.303, 0.169, d * 0.769), metal);
			if i == 0 {
				q.beam(
					center + v(0.083 * hand, -0.61, -0.37),
					center + v(0.083 * hand, 0.61, 0.37),
					0.096,
					CHALK,
				);
			}
		}
	}
	for i in 0..stories {
		let y = EAVES + i as f32 * step;
		let depth = 0.445 + 0.203 * h.unit(491 + i);
		let at = v(0., y + step * 0.529, front - depth);
		let pitch = (w * 0.331).min(1.789);
		let r = pitch * 0.51;
		q.block(at + Vec3::Z * (depth * 0.5 + 0.083), v(w - 0.44, step, depth + 0.089), hull);
		q.block(
			v(0., y, front - if occupied { 0.44 } else { 0.21 }),
			v(w - 0.094, 0.21, if occupied { 1.02 } else { 1.47 }),
			CHALK,
		);
		q.block(v(0., y + 0.124, front - 0.929), v(w - 0.174, 0.161, 0.146), metal);
		for j in -1..=1 {
			let yaw = -0.186 * j as f32;
			let pane = at + v(j as f32 * pitch, 0., if j == 0 { -0.296 } else { -0.134 });
			let glass =
				if j == 0 && h.unit(472 + i) > 0.49 { matte(0xe4b878) } else { glaze(0x345864) };
			q.section(pane, yaw, |q| port(q, r, glass, if j == 0 { BRONZE } else { metal }));
		}
		q.block(v(0., y + 0.346, front - 0.673), v(w * 0.914, 0.276, 0.443), lacquer(dye));
		for j in -2..=2 {
			let u = h.unit(740 + i * 5 + (j + 2) as u32);
			let p = v(j as f32 * w * 0.178, y + 0.477, front - 0.827);
			q.foliage(
				p,
				v(w * 0.115, 0.175 + u * 0.17, 0.243),
				Quat::from_rotation_z(u - 0.5),
				if u < 0.4 { 0x54753d } else { 0x315d46 },
			);
		}
	}
	// A low wheelhouse and swept rain hood shelter the penthouse.
	q.block(Vec3::Y * roof, v(w + 0.06, 0.238, d + 0.346), hull);
	q.ball(v(0., roof, front - 0.223), v(w * 0.547, 0.237, 0.913), metal);
	// Larger lots trade the wheelhouse for a sheltered drying deck or a
	// storm collector with a raised copper throat.
	if d >= 5.4 && h.unit(872) < 0.64 {
		if h.unit(873) < 0.5 {
			for sign in [-1., 1.] {
				let y = 1.46 + sign * 0.24;
				q.block(v(0., roof + y * 0.5, sign * 2.1), v(w * 0.76, y, 0.12), metal);
			}
			q.arc_sail(
				v(0., roof + 1.22, -2.1),
				v(0., roof + 1.70, 2.1),
				w * 0.8,
				0.38,
				cloth(dye),
			);
		} else {
			let height = 1.23 + h.unit(875) * 1.75;
			q.cone(v(0., roof + height * 0.5, 0.), 1.39, 0.76, height, metal);
			q.cone(v(0., roof + height + 0.26, 0.), 0.71, 1.62, 0.59, BRONZE);
			q.torus(v(0., roof + height + 0.55, 0.), 1.62, 0.09, Quat::IDENTITY, hull);
		}
		return;
	}
	let cabin = v((h.unit(771) - 0.5) * w * 0.28, roof + 0.656, 0.);
	q.batter(cabin, v(w * 0.628, 1.155, d * 0.661), 0.808, metal);
	q.block(cabin - Vec3::Z * (d * 0.294), v(w * 0.497, 0.546, 0.173), GLASS);
	q.ball(cabin + Vec3::Y * 0.519, v(w * 0.317, 0.268, d * 0.352), CHALK);
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn canal_jambs_change_finish_as_a_pair() {
		let mut variants = [0, 0];
		for seed in 0..64 {
			let pair = |occupied| {
				let mut q = Quarter::default();
				build(&mut q, SeededHash::new(seed), 5., 5., 0, Style::Canal, occupied);
				let shafts = q
					.parts
					.iter()
					.filter(|p| p.form == Form::Frustum(1000) && p.scale == v(0.125, 2.64, 0.125))
					.copied()
					.collect::<Vec<_>>();
				assert_eq!(shafts.len(), 2);
				assert_eq!(shafts[0].finish, shafts[1].finish);
				shafts[0]
			};
			let original = pair(false);
			let fitted = pair(true);
			assert_eq!(original.finish_kind(), Finish::Alloy);
			assert_eq!(original, Instance { finish: original.finish, ..fitted });
			assert_eq!(original.finish & 0xffffff, fitted.finish & 0xffffff);
			match fitted.finish_kind() {
				Finish::BandedAlloy => variants[0] += 1,
				Finish::Alloy => variants[1] += 1,
				kind => panic!("unexpected shaft finish {kind:?}"),
			}
		}
		assert!(variants.iter().all(|&n| n > 0));
	}

	#[test]
	fn street_shells_fit_the_lot_budget() {
		for style in STYLES {
			for seed in 0..64 {
				let mut q = Quarter::default();
				build(
					&mut q,
					SeededHash::new(seed),
					4.4 + 0.1 * (seed % 32) as f32,
					if seed < 32 { 4.1 } else { 6. },
					seed % 4,
					style,
					false,
				);
				assert!(
					q.parts.len() < 115,
					"style {style:?}, seed {seed}: {} pieces",
					q.parts.len()
				);
				assert!(q
					.parts
					.iter()
					.all(|part| part.scale.min_element() > 0. && part.rotation.is_normalized()));
			}
		}
	}
}

pub(super) fn sector_clock(q: &mut Quarter, h: SeededHash, dial: Vec3, metal: u32) {
	// A vertical escapement hangs below a sector of blue enamel.
	// The outer arc counts daylight, the inner one counts the flood.
	let face = dial - Vec3::Z * 0.035;
	q.arc(face, v(0.73, 0.73, 0.119), Quat::IDENTITY, 230, 36, metal);
	q.arc(face - Vec3::Z * 0.064, v(0.68, 0.68, 0.04), Quat::IDENTITY, 218, 63, tessera(0x17444d));
	q.arc(face - Vec3::Z * 0.07, v(0.745, 0.745, 0.071), Quat::IDENTITY, 244, 94, BRONZE);
	q.arc(face - Vec3::Z * 0.104, v(0.44, 0.44, 0.05), Quat::IDENTITY, 181, 88, marble(0xffebc9));
	for i in -2..=2 {
		let turn = Quat::from_rotation_z(i as f32 * 0.78);
		q.arc(face - Vec3::Z * 0.112, v(0.68, 0.68, 0.042), turn, 6, 74, BRONZE);
	}
	let pin = face - Vec3::Z * 0.174;
	let turn = Quat::from_rotation_z((h.unit(770) - 0.5) * 3.45);
	q.beam(pin - turn * Vec3::Y * 0.21, pin + turn * Vec3::Y * 0.84, 0.047, brass(0xf1c582));
	q.beam(pin, pin - Vec3::Y * 0.79, 0.038, BRONZE);
	q.rot(pin - Vec3::Y * 0.72, v(0.18, 0.18, 0.16), Quat::from_rotation_z(PI * 0.25), BRONZE);
	if !q.views.iter().any(|view| view.name == "dial") {
		q.view("dial", dial + v(-1.1, -0.72, -2.7), dial, 0.88);
	}
}
