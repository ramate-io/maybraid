//! Addresses for the Crown of the Ridge developments. Every home keeps the
//! River Hollow stair, furnishings and room selection. Local -Z is the door.
use super::*;
use houses::{Style, EAVES};

/// Architectural dress of one hillside address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::quarters) enum Dress {
	/// Attached party-wall tenement with jettied timber bays.
	Tenement,
	/// Narrow townhouse under a steep slate gable.
	Townhouse,
	/// East Ridge shop with its garden door one storey uphill.
	EastRidge,
	/// Detached Confluence house.
	Mixed,
	/// Low orchard cottage.
	Orchard,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::quarters) struct Lot {
	pub at: Vec3,
	pub yaw: f32,
	pub half: Vec2,
	pub lofts: u8,
	pub dress: Dress,
	/// Depth of the rear garden. East Ridge opens it from the upper floor.
	pub garden: f32,
	/// Whether the garden opens onward to a public way.
	pub open: bool,
}

impl Lot {
	pub fn new(at: Vec3, yaw: f32, half: Vec2, lofts: u8, dress: Dress) -> Self {
		Self { at, yaw, half, lofts: lofts.min(4), dress, garden: 0., open: false }
	}
	/// Height of the East Ridge garden floor above the shop.
	pub const GARDEN: f32 = EAVES;
}

#[derive(Default)]
pub(in crate::quarters) struct Register {
	lots: Vec<Lot>,
}

const TIMBER: u32 = wood(0x4a3129);
const OAK: u32 = wood(0x8a5a3a);
const PANE: u32 = glaze(0x263a40);
const SLATES: [u32; 5] = [0x34404e, 0x2f4f52, 0x5a3f3c, 0x454a58, 0x7a4636];
const LIMES: [u32; 7] = [0xe3d2b4, 0xcfa77e, 0xd9c3a5, 0xb98a6a, 0xc9c6b4, 0xe8dcc4, 0xa9b4a8];
const PAINTS: [u32; 4] = [0x2c5f5c, 0x8e3f30, 0x2f4a68, 0x5b6a3e];

impl Register {
	pub fn add(&mut self, lot: Lot) {
		self.lots.push(lot);
	}

	fn home(lot: Lot, k: SeededHash) -> Home {
		let east = lot.dress == Dress::EastRidge;
		let style = match lot.dress {
			Dress::Mixed => [Style::Canal, Style::Clock, Style::Canal][(k.unit(7) * 2.99) as usize],
			Dress::Orchard if k.unit(7) < 0.5 => Style::Clock,
			_ => Style::Ridge,
		};
		Home {
			style: Some(style),
			at: lot.at,
			yaw: lot.yaw,
			a: lot.half.x,
			b: lot.half.y,
			side: if k.unit(321) < 0.5 { -1. } else { 1. },
			court: lot.garden,
			raised: east,
			loft_count: if east { None } else { Some(lot.lofts) },
			bridge: None,
			alley: lot.open.then_some(Exit::Street(lot.at)),
		}
	}

	/// Expand every address and hand the room plan to the quarter.
	pub fn finish(self, q: &mut Quarter, seed: u32, distant: bool) {
		let homes: Vec<_> = self
			.lots
			.iter()
			.enumerate()
			.map(|(i, &lot)| Self::home(lot, SeededHash::new(seed.wrapping_add(3571 * i as u32))))
			.collect();
		let plan = HollowPlan { seed, homes: homes.into_boxed_slice(), chime: None };
		for id in plan.rooms() {
			let lot = self.lots[id.0 as usize];
			let (h, k, trade) = (plan.home(id), plan.hash(id), plan.trade(id));
			q.section(h.at, h.yaw, |q| match lot.dress {
				Dress::EastRidge if distant => {
					let top = EAVES + h.lofts(k).1;
					mass(q, h, top, Style::Ridge.wall(k, trade));
					gable(q, h, top, SLATES[(k.unit(11) * 3.99) as usize], 1.5);
					if h.court > 0. {
						q.block(
							v(-0.67 * h.side, EAVES - 0.12, h.b + h.court * 0.5),
							v(2.5, 0.24, h.court),
							0xb89770,
						);
					}
				}
				Dress::EastRidge => ridge::build(q, h, k, trade),
				Dress::Mixed if distant => {
					let style = h.style.unwrap_or(Style::Canal);
					let (n, rise) = h.lofts(k);
					let top = EAVES + rise * f32::from(n);
					mass(q, h, top, style.wall(k, trade));
					let trim = if style == Style::Canal { 0x367776 } else { 0x4a5058 };
					q.block(v(0., top + 0.2, 0.), v(2. * h.a + 0.6, 0.5, 2. * h.b + 0.6), trim);
					gable(q, h, top + 0.3, trim, 1.3);
				}
				Dress::Mixed => {
					confluence::build(q, h, h.style.unwrap_or(Style::Canal), k, trade);
				}
				dress => row_house(q, h, k, trade, dress, distant),
			});
		}
		if !distant && !plan.homes.is_empty() {
			q.hollow = Some(plan);
		}
	}
}

fn mass(q: &mut Quarter, h: Home, top: f32, wall: u32) {
	q.block(v(0., top * 0.5, 0.), v(2. * h.a, top, 2. * h.b), wall);
	q.block(v(0., 1.3, -h.b), v(h.a * 1.5, 2.5, 0.2), 0x4e342a);
	let mut y = EAVES + 1.3;
	while y < top - 0.8 {
		q.block(v(0., y, -h.b), v(h.a * 1.5, 1.2, 0.24), 0x33444a);
		y += 2.8;
	}
}

/// Steep two-pitch roof with its ridge parallel to the street.
fn gable(q: &mut Quarter, h: Home, top: f32, tint: u32, pitch: f32) {
	let run = h.b + 0.45;
	let angle = pitch.atan2(run);
	for s in [-1., 1.] {
		q.rot(
			v(0., top + pitch * 0.5, s * run * 0.5),
			v(2. * h.a + 0.3, 0.3, run.hypot(pitch) + 0.2),
			Quat::from_rotation_x(s * angle),
			tint,
		);
	}
	q.block(v(0., top + pitch, 0.), v(2. * h.a + 0.4, 0.28, 0.4), 0x8a6a50);
}

fn row_house(q: &mut Quarter, h: Home, k: SeededHash, trade: u32, dress: Dress, distant: bool) {
	let (a, b) = (h.a, h.b);
	let (n, rise) = h.lofts(k);
	let roof = EAVES + f32::from(n) * rise;
	let tone = LIMES[(k.unit(81) * 6.99) as usize];
	let paint = PAINTS[trade as usize];
	let slate = SLATES[(k.unit(291) * 4.99) as usize];
	let lime = Finish::WornLime.tint(tone);
	let trim = lacquer(paint);
	let jetty = match dress {
		Dress::Tenement => 0.5,
		Dress::Townhouse => 0.18,
		_ => 0.1,
	};
	if distant {
		mass(q, h, roof, tone);
		q.block(v(0., EAVES, -b - 0.3), v(2. * a, 0.3, 0.8), paint);
	} else {
		q.block(v(0., 0.017, 0.), v(a * 2., 0.034, b * 2.), wood(0xb98757));
		for s in [-1., 1.] {
			q.block(v(s * (a - 0.07), EAVES * 0.5, 0.), v(0.14, EAVES, b * 2.), lime);
			let x = s * (a + 1.04) * 0.5;
			q.block(v(x, 1.4, -b + 0.06), v(a - 1.04, 2.8, 0.12), ashlar(0x9a8672));
			q.block(v(x, 1.6, -b - 0.04), v(a - 1.5, 1.2, 0.12), PANE);
			q.block(v(x, 0.98, -b - 0.18), v(a - 1.2, 0.12, 0.5), TIMBER);
			for u in [1.08, a - 0.14] {
				q.block(v(s * u, 1.38, -b - 0.08), v(0.2, 2.76, 0.26), TIMBER);
			}
			q.block(v(x, 1.6, -b - 0.12), v(0.07, 1.2, 0.08), OAK);
		}
		q.block(v(0., 2.56, -b), v(2. * a, 0.45, 0.36), trim);
		q.block(v(0., 2.8, -b - 0.1), v(2. * a, 0.18, 0.7), TIMBER);
		confluence::finish(q, h, Style::Ridge, k, trade, tone);
		for i in 0..n {
			let y = EAVES + f32::from(i) * rise;
			let front = -b - jetty;
			q.block(
				v(0., y + rise * 0.5, front + jetty * 0.5),
				v(2. * a - 0.06, rise, jetty),
				lime,
			);
			q.block(v(0., y, front), v(2. * a, 0.16, 0.36), TIMBER);
			for s in [-1., 1.] {
				let p = v(s * a * 0.47, y + rise * 0.52, front - 0.05);
				q.block(p, v(1.3, 1.45, 0.12), PANE);
				q.block(p - Vec3::Z * 0.08, v(0.08, 1.47, 0.08), OAK);
				q.block(p - Vec3::Y * 0.8, v(1.7, 0.12, 0.42), OAK);
				q.block(p + Vec3::Y * 0.8, v(1.7, 0.14, 0.3), TIMBER);
				if dress == Dress::Townhouse {
					for e in [-1., 1.] {
						q.block(p + v(e * 0.9, 0., -0.04), v(0.42, 1.5, 0.08), trim);
					}
				} else {
					q.beam(
						v(s * (a - 0.15), y + 0.1, front - 0.03),
						v(s * (a - 0.15), y + rise - 0.1, front - 0.03),
						0.16,
						TIMBER,
					);
				}
			}
			if dress == Dress::Tenement && i % 2 == 0 {
				// A drying gallery projects over the lane above head height.
				q.block(v(0., y + 0.02, front - 0.5), v(a * 1.7, 0.14, 1.0), TIMBER);
				q.block(v(0., y + 0.95, front - 0.96), v(a * 1.7, 0.1, 0.12), OAK);
				for j in -3..=3 {
					q.block(
						v(j as f32 * a * 0.27, y + 0.5, front - 0.96),
						v(0.07, 0.9, 0.07),
						TIMBER,
					);
				}
				let x = (k.unit(400 + u32::from(i)) - 0.5) * a;
				q.block(v(x, y + 0.55, front - 1.04), v(1.3, 0.9, 0.04), cloth(paint));
			}
		}
		if n == 0 {
			q.block(v(0., EAVES - 0.09, 0.), v(2. * a, 0.16, 2. * b), TIMBER);
		}
	}
	let skin = if distant { slate } else { Finish::Slate.tint(slate) };
	match dress {
		Dress::Tenement if k.unit(279) < 0.45 => {
			q.block(
				v(0., roof + 0.1, -jetty * 0.5),
				v(2. * a, 0.24, 2. * b + jetty + 0.3),
				if distant { paint } else { trim },
			);
			for z in [-b - jetty, b] {
				q.block(
					v(0., roof + 0.55, z),
					v(2. * a, 0.8, 0.22),
					if distant { tone } else { lime },
				);
			}
			q.block(
				v(a * 0.4, roof + 1.3, 0.8),
				v(2.8, 2.4, 3.),
				if distant { tone } else { lime },
			);
			q.block(v(a * 0.4, roof + 2.6, 0.8), v(3.2, 0.24, 3.4), skin);
		}
		Dress::Townhouse => {
			// Gable end to the street, with a chimney on the party wall.
			let pitch = 2.4 + k.unit(33) * 1.2;
			let run = a + 0.1;
			let angle = pitch.atan2(run);
			for s in [-1., 1.] {
				q.rot(
					v(s * run * 0.5, roof + pitch * 0.5, -jetty * 0.5),
					v(run.hypot(pitch) + 0.15, 0.28, 2. * b + jetty + 0.7),
					Quat::from_rotation_z(-s * angle),
					skin,
				);
			}
			for j in 0..4 {
				let t = (j as f32 + 0.5) / 4.;
				q.block(
					v(0., roof + pitch * t, 0.),
					v(2. * a * (1. - t), pitch / 4., 2. * b),
					if distant { tone } else { lime },
				);
			}
			q.block(
				v(a - 0.6, roof + pitch * 0.6, b * 0.4),
				v(0.8, pitch * 1.3, 0.9),
				if distant { 0x8a7464 } else { ashlar(0x8a7464) },
			);
			if !distant {
				q.block(v(0., roof + pitch * 0.35, -b - 0.04), v(0.8, 0.9, 0.1), PANE);
			}
		}
		_ => {
			if distant {
				gable(q, h, roof, slate, 1.9);
			} else {
				q.block(
					v(0., roof + 0.05, -jetty * 0.5),
					v(2. * a + 0.2, 0.24, 2. * b + jetty + 0.4),
					TIMBER,
				);
				q.giwa(
					v(0., roof + 0.1, -jetty * 0.5),
					2. * a + 0.5,
					2. * b + jetty + 0.9,
					2.1,
					slate,
				);
			}
		}
	}
}

/// Walk from outside each door up every flight. Used by the Crown checks.
#[cfg(test)]
pub(in crate::quarters) fn routes(plan: &HollowPlan) -> Vec<Vec<Vec3>> {
	plan.rooms()
		.map(|id| {
			let h = plan.home(id);
			let k = plan.hash(id);
			let (n, rise) = h.lofts(k);
			// Homes with a fixed loft count take the guarded alley stairs.
			let guarded = h.loft_count.is_some();
			let corner = stairs::Plan::for_home(h, k) == stairs::Plan::Corner;
			let (start, turn) =
				if guarded { (-h.b + 0.86, h.b - 0.86) } else { (-h.b + 0.495, h.b - 0.48) };
			let mut path = vec![h.world(0., 0., -h.b - 1.2), h.world(0., 0.034, start)];
			let deck = h.raised && ridge::roof(h, k) == ridge::Roof::Terrace;
			for floor in 0..n + u8::from(deck) {
				let y = EAVES + f32::from(floor) * rise;
				let low = if floor == 0 { 0. } else { y - rise };
				let mid = (low + y) * 0.5;
				if guarded {
					let lower = h.a - if corner { 0.82 } else { 0.76 };
					path.extend([h.world(lower, low.max(0.034), start), h.world(lower, mid, turn)]);
					if corner {
						let (exit, aisle) = (-h.a + 1.0, h.b - 2.35);
						path.extend([
							h.world(exit, y, turn),
							h.world(exit, y, aisle),
							h.world(-0.67, y, aisle),
						]);
					} else {
						path.extend([
							h.world(h.a - 2.03, mid, turn),
							h.world(h.a - 2.03, y, start),
						]);
					}
				} else {
					path.extend([
						h.world(h.a - 0.595, low.max(0.034), start),
						h.world(h.a - 0.595, mid, turn),
						h.world(h.a - 1.56, mid, turn),
						h.world(h.a - 1.56, y, start),
					]);
				}
				path.push(h.world(-0.67, y, start));
			}
			path
		})
		.collect()
}

/// From the garden floor of a raised East Ridge home out through its garden.
#[cfg(test)]
pub(in crate::quarters) fn gardens(plan: &HollowPlan) -> Vec<Vec<Vec3>> {
	plan.homes
		.iter()
		.filter(|h| h.raised && h.court > 0.)
		.map(|h| {
			let mut path = vec![h.world(-0.67, EAVES, -h.b + 0.495), h.yard()];
			if h.alley.is_some() {
				path.push(h.outlet());
				path.push(h.outlet() + h.axis() * 1.4);
			}
			path
		})
		.collect()
}
