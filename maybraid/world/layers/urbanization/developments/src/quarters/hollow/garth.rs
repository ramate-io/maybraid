//! Party-wall houses for the temple-garden family. They keep the River
//! Hollow stairs, furnishings and room selection under planted roofs.
use super::*;
use houses::{Style, EAVES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::quarters) enum Roof {
	Mixed,
	Garden,
	Dome,
	Tile,
	Kiosk,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::quarters) struct Lot {
	pub at: Vec3,
	pub yaw: f32,
	pub a: f32,
	pub b: f32,
	pub lofts: u8,
	pub roof: Roof,
	pub tone: u32,
}

const POST: u32 = wood(0x5e3a2a);
const CAP: u32 = wood(0x94603a);
const SHADOW: u32 = glaze(0x263634);
const LEAF: [u32; 3] = [0x3f6b38, 0x557f3c, 0x6f9142];

pub(in crate::quarters) fn raise(q: &mut Quarter, seed: u32, lots: &[Lot], distant: bool) {
	let homes: Box<[Home]> = lots
		.iter()
		.enumerate()
		.map(|(i, lot)| Home {
			style: Some(Style::Ridge),
			at: lot.at,
			yaw: lot.yaw,
			a: lot.a,
			b: lot.b,
			side: if SeededHash::new(seed).unit(190 + i as u32) < 0.5 { -1. } else { 1. },
			court: 0.,
			raised: false,
			loft_count: Some(lot.lofts.clamp(1, 4)),
			bridge: None,
			alley: None,
		})
		.collect();
	let plan = HollowPlan { homes, seed, chime: None };
	let frame = |l: &Lot| bevy_math::Quat::from_rotation_y(l.yaw);
	for (id, lot) in plan.rooms().zip(lots) {
		let home = plan.home(id);
		// A rear wall shared with a neighbour stays plain.
		let open = [-0.8, 0., 0.8].into_iter().all(|u| {
			let p = lot.at + frame(lot) * v(u * lot.a, 0., lot.b + 0.8);
			lots.iter().all(|o| {
				let d = frame(o).inverse() * (p - o.at);
				d.y.abs() > 3. || d.x.abs() > o.a || d.z.abs() > o.b
			})
		});
		q.section(home.at, home.yaw, |q| {
			house(q, home, *lot, plan.hash(id), plan.trade(id), distant, open)
		});
	}
	if !distant {
		q.hollow = Some(plan);
	}
}

/// Door, stair foot and top landing of every house, for walk tests.
#[cfg(test)]
pub(in crate::quarters) fn climbs(plan: &HollowPlan) -> Vec<Vec<Vec3>> {
	plan.rooms()
		.map(|id| {
			let h = plan.home(id);
			let (n, rise) = h.lofts(plan.hash(id));
			let start = -h.b + 0.86;
			let turn = h.b - 0.86;
			let corner = stairs::Plan::for_home(h, plan.hash(id)) == stairs::Plan::Corner;
			let lower = h.a - if corner { 0.82 } else { 0.76 };
			let mut path = vec![h.world(0., 0., -h.b - 1.0), h.world(0., 0.034, start)];
			for floor in 0..n {
				let y = EAVES + f32::from(floor) * rise;
				let low = if floor == 0 { 0. } else { y - rise };
				let mid = (low + y) * 0.5;
				path.extend([h.world(lower, low.max(0.034), start), h.world(lower, mid, turn)]);
				if corner {
					let (exit, aisle) = (-h.a + 1.0, h.b - 2.35);
					path.extend([
						h.world(exit, y, turn),
						h.world(exit, y, aisle),
						h.world(-0.67, y, aisle),
					]);
				} else {
					path.extend([h.world(h.a - 2.03, mid, turn), h.world(h.a - 2.03, y, start)]);
				}
				path.push(h.world(-0.67, y, start));
			}
			path
		})
		.collect()
}

/// A dome that stays above its springing line.
fn dome(q: &mut Quarter, at: Vec3, r: f32, c: u32) {
	let mut y = at.y;
	for (a, b, h) in [(1., 0.9, 0.35), (0.9, 0.62, 0.3), (0.62, 0.15, 0.25)] {
		q.cone(at.with_y(y + r * h * 0.5), r * a, r * b, r * h, c);
		y += r * h;
	}
}

fn house(q: &mut Quarter, h: Home, lot: Lot, k: SeededHash, trade: u32, distant: bool, open: bool) {
	let (a, b) = (h.a, h.b);
	let (n, rise) = h.lofts(k);
	let roof = EAVES + f32::from(n) * rise;
	let tone = lot.tone;
	let lime = Finish::WornLime.tint(tone);
	let paint = [0x2c6a5c, 0x9c4832, 0x2c4f7a, 0xa8742e][trade as usize];
	let trim = lacquer(paint);
	if distant {
		q.block(v(0., roof * 0.5, 0.), v(2. * a, roof, 2. * b), tone);
		q.block(v(0., 1.33, -b), v(a * 1.5, 2.62, 0.2), 0x5c3729);
		if k.unit(450) < 0.7 {
			q.block(v((k.unit(451) - 0.5) * a, roof * 0.7, b), v(2.2, roof * 0.6, 0.4), LEAF[1]);
		}
		for i in 0..n {
			let y = EAVES + (f32::from(i) + 0.5) * rise;
			q.block(v(0., y, -b), v(1.4 * a, rise * 0.5, 0.24), paint);
			q.block(v(0., y, b), v(a, 1.1, 0.2), 0x51423a);
		}
	} else {
		q.block(v(0., 0.017, 0.), v(a * 2., 0.034, b * 2.), wood(0xb98757));
		for s in [-1., 1.] {
			q.block(v(s * (a - 0.07), EAVES * 0.5, 0.), v(0.14, EAVES, b * 2.), lime);
			let x = s * (a + 1.04) * 0.5;
			q.block(v(x, 1.4, -b + 0.052), v(a - 1.04, 2.8, 0.104), lime);
			q.block(v(x, 0.45, -b - 0.06), v(a - 1.1, 0.9, 0.2), ashlar(0x9d8268));
			q.block(v(x, 1.6, -b - 0.04), v(a - 1.5, 1.2, 0.12), SHADOW);
			q.block(v(s * 1.08, 1.3, -b - 0.06), v(0.2, 2.6, 0.22), ashlar(0xb8a084));
		}
		q.arc(v(0., 2.3, -b - 0.08), v(1.2, 0.6, 0.2), Quat::IDENTITY, 180, 80, ashlar(0xb8a084));
		q.block(v(0., 2.56, -b), v(2. * a, 0.45, 0.3), trim);
		confluence::finish(q, h, Style::Ridge, k, trade, tone);
		// The rear often faces a street, so dress it as a second front.
		q.block(v(0., 0.5, b + 0.06), v(2. * a, 1.0, 0.12), ashlar(0x9d8268));
		q.block(v(0., 1.15, b + 0.1), v(1.5, 2.3, 0.12), trim);
		q.arc(v(0., 2.3, b + 0.12), v(0.95, 0.5, 0.16), Quat::IDENTITY, 180, 70, ashlar(0xb8a084));
		q.block(v(-a * 0.55, 1.7, b + 0.06), v(1.2, 1.1, 0.1), SHADOW);
		q.block(v(0., EAVES, b + 0.08), v(2. * a, 0.18, 0.2), CAP);
		for i in 0..if open { n } else { 0 } {
			let y = EAVES + (f32::from(i) + 0.52) * rise;
			for s in [-1., 1.] {
				let p = v(s * a * 0.48, y, b + 0.05);
				q.block(p, v(1.1, 1.4, 0.12), SHADOW);
				q.arc(p + Vec3::Y * 0.7, v(0.55, 0.4, 0.12), Quat::IDENTITY, 180, 1, SHADOW);
				q.block(p + v(0., -0.8, 0.12), v(1.4, 0.24, 0.3), CAP);
				q.ball(
					p + v(0., -0.62, 0.16),
					v(0.68, 0.26, 0.22),
					matte(if k.unit(460 + u32::from(i)) < 0.25 {
						0xd0607e
					} else {
						LEAF[(i % 3) as usize]
					}),
				);
			}
			if i == 0 {
				q.block(v(0., y - rise * 0.52, b + 0.06), v(2. * a, 0.14, 0.2), POST);
			}
		}
		if k.unit(450) < 0.7 {
			let x = (k.unit(451) - 0.5) * a;
			let len = roof * (0.4 + 0.4 * k.unit(452));
			// Thin mats of ivy carry no collision.
			let leaf = matte(LEAF[(k.unit(453) * 2.9) as usize]);
			q.block(v(x, roof - len * 0.5, b + 0.12), v(1.8, len, 0.05), leaf);
			q.block(
				v(x + 0.9, roof - len * 0.3, b + 0.16),
				v(1.2, len * 0.6, 0.05),
				matte(if k.unit(454) < 0.3 { 0xc8507a } else { LEAF[2] }),
			);
			q.block(
				v(x - 0.8, roof - len * 0.2, b + 0.16),
				v(1.0, len * 0.4, 0.05),
				matte(LEAF[0]),
			);
			q.foliage(v(x, roof - 0.6, b + 0.3), v(1.4, 1.0, 0.5), Quat::IDENTITY, LEAF[1]);
		}
		for i in 0..n {
			let y = EAVES + f32::from(i) * rise;
			q.block(v(0., y, -b - 0.05), v(2. * a, 0.16, 0.24), POST);
			for s in [-1., 1.] {
				let p = v(s * a * 0.48, y + rise * 0.52, -b - 0.04);
				q.block(p, v(1.2, 1.4, 0.12), SHADOW);
				q.arc(p + Vec3::Y * 0.7, v(0.6, 0.4, 0.12), Quat::IDENTITY, 180, 1, SHADOW);
				for edge in [-1., 1.] {
					q.block(p + v(edge * 0.82, 0., -0.04), v(0.42, 1.45, 0.08), trim);
				}
				q.block(p + v(0., -0.8, -0.2), v(1.5, 0.26, 0.4), CAP);
				let leaf = if k.unit(60 + u32::from(i)) < 0.25 {
					0xd0607e
				} else {
					LEAF[(i % 3) as usize]
				};
				q.ball(p + v(0., -0.62, -0.24), v(0.72, 0.26, 0.24), matte(leaf));
				if k.unit(70 + u32::from(i) * 3 + u32::from(s > 0.)) < 0.4 {
					q.ball(p + v(0.4, -1.2, -0.36), v(0.26, 0.6, 0.12), matte(LEAF[0]));
				}
			}
		}
	}
	q.block(v(0., roof + 0.08, 0.), v(2. * a, 0.22, 2. * b + 0.3), trim);
	let top = roof + 0.19;
	let parapet = |q: &mut Quarter| {
		for z in [-b, b] {
			q.block(v(0., top + 0.3, z * 0.98), v(2. * a, 0.6, 0.2), lime);
		}
		for x in [-a, a] {
			q.block(v(x * 0.97, top + 0.3, 0.), v(0.2, 0.6, 2. * b), lime);
		}
	};
	match lot.roof {
		Roof::Garden | Roof::Mixed => {
			q.block(v(0., top + 0.08, 0.), v(2. * a - 0.3, 0.16, 2. * b - 0.3), matte(0x5d7a3a));
			parapet(q);
			let count = if distant { 2 } else { 5 };
			for i in 0..count {
				let key = 400 + i * 5;
				let p =
					v((k.unit(key) - 0.5) * a * 1.3, top + 0.5, (k.unit(key + 1) - 0.5) * b * 1.3);
				let r = 0.8 + k.unit(key + 2) * 0.7;
				q.ball(p + Vec3::Y * r * 0.3, v(r, r * 0.7, r), matte(LEAF[i as usize % 3]));
			}
			if k.unit(430) < 0.75 {
				let p = v(a * 0.3, top, b * 0.3);
				q.cylinder(p + Vec3::Y * 1.0, 0.14, 2.0, POST);
				q.ball(p + Vec3::Y * 2.8, v(2.1, 1.6, 2.1), matte(LEAF[1]));
				q.ball(p + v(-1.2, 2.3, 0.6), v(1.4, 1.1, 1.4), matte(LEAF[2]));
			}
		}
		Roof::Dome => {
			parapet(q);
			let r = a.min(b) * 0.62;
			q.cylinder(v(0., top + 0.5, 0.), r, 1.0, lime);
			dome(q, v(0., top + 1.0, 0.), r * 0.95, tile(paint));
			q.cone(v(0., top + 1.0 + r * 1.1, 0.), 0.18, 0.03, r * 0.6, brass(0xd0a050));
		}
		Roof::Tile => {
			let clay = tile([0xb5653e, 0x3f7a6a, 0xa8553a][(k.unit(440) * 2.99) as usize]);
			for s in [-1., 1.] {
				q.rot(
					v(0., top + 0.7, s * b * 0.5),
					v(2. * a + 0.1, 0.24, b * 1.12),
					Quat::from_rotation_x(s * (1.4 / b).atan()),
					clay,
				);
			}
			q.block(v(0., top + 0.5, 0.), v(2. * a - 0.2, 1.0, b * 0.8), lime);
		}
		Roof::Kiosk => {
			parapet(q);
			let p = v(-a * 0.2, top, b * 0.2);
			for (x, z) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
				q.block(p + v(x * 1.2, 1.2, z * 1.2), v(0.22, 2.4, 0.22), lime);
			}
			q.block(p + Vec3::Y * 2.5, v(3.2, 0.24, 3.2), lime);
			dome(q, p + Vec3::Y * 2.6, 1.4, tile(paint));
			q.ball(v(a * 0.5, top + 0.5, -b * 0.5), v(1.1, 0.8, 1.1), matte(LEAF[0]));
		}
	}
}
