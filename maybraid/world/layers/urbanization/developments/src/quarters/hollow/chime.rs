//! Dusk Chime. Two back lanes split each row of six shops. Their adjoining
//! households share a threshold either at shop level or one flight above.
use super::*;
use houses::{Style, EAVES};

mod plan;
mod rooms;
pub(crate) use plan::{Pattern, PLAZA, SPLIT};
const POST: u32 = wood(0x542f25);
const TILE: u32 = glaze(0x304749);
const RIM: u32 = alloy(0x768282);
const IVORY: u32 = glaze(0xe3ce97);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Court {
	Private,
	Yard,
	Workshop,
	Gallery,
	Garden,
	House,
	Square,
}
impl Court {
	fn high(self) -> bool {
		matches!(self, Self::Garden | Self::Gallery | Self::House)
	}
	fn covered(self) -> bool {
		matches!(self, Self::Workshop | Self::Gallery | Self::House)
	}
}

// Reserve a ground route and a high one on different landings. The
// remaining pairs can keep their own gardens behind a closed back wall.
fn court(seed: u32, row: usize, bay: usize) -> Court {
	let k = SeededHash::new(seed);
	let salt = (row * 2 + bay) as u32;
	let favored = usize::from(k.unit(904 + row as u32) < 0.5) == bay;
	if favored {
		match row {
			1 => return Court::Yard,
			2 => return Court::Gallery,
			4 => return Court::Workshop,
			5 => return Court::Garden,
			_ => {}
		}
	}
	match (k.unit(970 + salt) * 6.) as u8 {
		0 | 1 => Court::Private,
		2 => Court::Workshop,
		3 => Court::Gallery,
		4 => Court::Garden,
		_ => Court::Yard,
	}
}
pub(in crate::quarters) fn joined(p: &HollowPlan, i: usize) -> bool {
	p.homes[i].alley.is_some()
}

pub(in crate::quarters) fn build(
	q: &mut Quarter,
	market: &OldCityMarket,
	seed: u32,
	pattern: Pattern,
) -> HollowPlan {
	let homes = market
		.buildings()
		.enumerate()
		.map(|(i, b)| {
			let k = SeededHash::new(seed.wrapping_add(3571 * i as u32));
			Home {
				at: v(b.center_xz.x, b.ground_height, b.center_xz.y),
				yaw: b.yaw,
				a: b.footprint.x * 0.5,
				b: b.footprint.y * 0.5,
				side: if k.unit(37) < 0.5 { -1. } else { 1. },
				style: Some(Style::Ridge),
				raised: false,
				loft_count: None,
				bridge: None,
				court: 0.,
				alley: None,
			}
		})
		.collect();
	let mut p = HollowPlan { seed, homes, chime: Some(pattern) };
	if let Some(r) = pattern.fork {
		let i = 6 * r + 2;
		let center = p.homes[i].at.midpoint(p.homes[i + 1].at);
		let h = &mut p.homes[i];
		h.at = center.with_z(market.nodes[r].position.y);
		h.a = 2.68;
		h.b = 3.08;
		h.yaw = FRAC_PI_2;
	}
	for row in 0..market.nodes.len() {
		for bay in 0..2 {
			let i = row * 6 + bay * 2 + 1;
			let kind = pattern.courts[row * 2 + bay];
			if matches!(kind, Court::Private | Court::Square) {
				continue;
			}
			// Opposite handed stairs put the two doorways on the same
			// side of the garden, even on a bend in the shopping street.
			// Square the backs to the shared beam. Even a small independent
			// skew puts a wide deck through the stair at the inner corner.
			let span = p.homes[i + 1].at - p.homes[i].at;
			p.homes[i].yaw = span.x.atan2(span.z);
			p.homes[i + 1].yaw = p.homes[i].yaw - PI;
			p.homes[i + 1].side = -p.homes[i].side;
			let length = p.homes[i].back().xz().distance(p.homes[i + 1].back().xz());
			for (a, b) in [(i, i + 1), (i + 1, i)] {
				let h = &mut p.homes[a];
				h.alley = Some(Exit::Court(HollowRoom(b as u8)));
				h.raised = kind.high();
				h.court = length * 0.5;
			}
			passage(q, p.homes[i], p.homes[i + 1], kind);
			if kind == Court::House {
				let mut pair = [p.homes[i], p.homes[i + 1]];
				for h in &mut pair {
					h.raised = false
				}
				passage(q, pair[0], pair[1], Court::Workshop);
			}
		}
	}
	for id in p.rooms() {
		let h = p.home(id);
		q.section(h.at, h.yaw, |q| shop_house(q, &p, id));
	}
	views(q, &p);
	p
}

fn stall(p: &HollowPlan, id: HollowRoom) -> bool {
	let h = p.home(id);
	matches!(id.0 % 6, 0 | 5) && h.lofts(p.hash(id)).0 == 0 && p.hash(id).unit(911) < 0.58
}

fn shop_house(q: &mut Quarter, p: &HollowPlan, id: HollowRoom) {
	let h = p.home(id);
	let (a, b) = (h.a, h.b);
	let k = p.hash(id);
	let trade = p.trade(id);
	let wall = Finish::WornLime.tint(Style::Ridge.wall(k, trade));
	let (lofts, rise) = h.lofts(k);
	let top = if lofts == 0 { EAVES } else { EAVES + rise };
	let back = -0.67 * h.side;
	if stall(p, id) {
		// An open bay on the edge gives the public landing a shaded seat.
		q.block(v(0., 0.017, 0.), v(a * 2., 0.034, b * 2.), Finish::StreetFlags.tint(0xc4a586));
		for x in [-a + 0.14, a - 0.14] {
			for z in [-b + 0.14, b - 0.14] {
				q.block(v(x, 1.41, z), v(0.16, EAVES, 0.16), POST);
				q.block(v(x, 0.21, z), v(0.24, 0.42, 0.24), stone(0x8b7b6c));
			}
			q.block(v(x, 2.62, 0.), v(0.22, 0.24, b * 2.), POST);
		}
		q.block(v(0., 0.53, b - 0.09), v(2. * a, 1.06, 0.18), wall);
		q.block(v(0., 1.09, b - 0.05), v(2. * a, 0.085, 0.24), POST);
		if !q.views.iter().any(|v| v.name == "open-stall") {
			q.view("open-stall", v(0., 1.57, -b - 1.12), v(-h.side * a * 0.48, 1.16, 0.68), 1.36);
		}
	} else {
		old_city::timber_front(q, k, a * 2., b * 2., trade, true, wall, false);
		// Fine reveal on the inside of the old posts. Stop at the lintel.
		if k.unit(955) < 0.48 {
			for x in [-1.265, 1.265] {
				q.block(v(x, 1.19, -b + 0.02), v(0.034, 2.38, 0.182), RIM);
			}
			q.block(v(0., 2.337, -b + 0.02), v(2.56, 0.041, 0.18), RIM);
		}
		if h.alley.is_some() && !h.raised
			|| p.chime.unwrap().house(id.0 as usize)
			|| p.chime.unwrap().island(id.0 as usize)
		{
			ridge::door(q, a, b - 0.05, EAVES, back, wall);
		} else {
			q.block(v(0., EAVES / 2., b - 0.05), v(a * 2., EAVES, 0.1), wall);
		}
	}
	q.group(Detail::Facade, |q| {
		shop::frontage(q, k, b * 2., trade);
	});
	if lofts > 0 {
		house::stair(q, h, EAVES, true);
		q.section(Vec3::Y * EAVES, 0., |q| {
			for hand in [-1., 1.] {
				q.block(v(hand * (a - 0.055), rise / 2., 0.), v(0.11, rise, 2. * b), wall);
				for z in [-b, 0., b] {
					q.block(v(hand * a, rise / 2., z), v(0.14, rise, 0.14), POST);
				}
				for y in [0.15, rise - 0.29] {
					q.block(v(hand * a, y, 0.), v(0.21, 0.126, b * 2.), POST);
				}
				// A high pane at the stair, lower shutters on the bed side.
				let stair = hand == h.side;
				let pane = if stair { 0.54 } else { 1.06 };
				let tone = if k.unit(120) < 0.38 { matte(0xd3a670) } else { glaze(0x3d5350) };
				q.section(v(hand * a, 1.96 - pane * 0.5, -b * 0.47), -hand * FRAC_PI_2, |q| {
					q.block(v(0., 0., -0.033), v(b - 0.38, pane, 0.078), tone);
					q.group(Detail::Facade, |q| {
						for j in -3..=3 {
							q.block(
								v(j as f32 * (b - 0.38) / 6., 0., -0.087),
								v(0.047, pane, 0.059),
								POST,
							);
						}
						for y in [-pane * 0.5, pane * 0.5] {
							q.block(v(0., y, -0.094), v(b - 0.25, 0.076, 0.188), wood(0x774331));
						}
					});
				});
				// The screen can slide over the wall beside the window.
				let x = hand * (a - 0.49);
				q.block(v(x, 1.39, -b - 0.085), v(0.69, 1.31, 0.068), wood(0x85563c));
				for j in -2..=2 {
					q.block(v(x + 0.128 * j as f32, 1.39, -b - 0.14), v(0.039, 1.31, 0.067), POST);
				}
			}
			ridge::window(q, a, -b, rise, 0., 2. * a - 1.73, wall);
			if h.raised {
				ridge::door(q, a, b - 0.05, rise, back, wall)
			} else {
				ridge::window(q, a, b, rise, back, 1.48, wall)
			}
			q.block(v(0., 0.56, -b - 0.12), v(2. * a + 0.12, 0.136, 0.38), POST);
			if k.unit(902) < 0.55 {
				// Faded linen tied back on one side of the upper window.
				let left = k.unit(950) * 0.35 + 0.28;
				for j in 0..5 {
					let drop = left + (j as f32 - 1.).abs() * 0.086;
					let width = (a * 2. - 1.66) / 5.;
					q.block(
						v((j as f32 - 2.) * width, 2.1 - drop * 0.5, -b - 0.152),
						v(width - 0.009, drop, 0.034),
						cloth([0xbc8748, 0x935348, 0x557371, 0x7d6259][trade as usize]),
					);
				}
			}
		});
	}
	if k.unit(112) < 0.36 || h.raised && k.unit(91) < 0.35 {
		old_city::roof_deck(q, k, 2. * a, 2. * b, top, wall);
	} else {
		let tile = [0x284247, 0x4a4541, 0x364751, 0x57413a][(k.unit(11) * 3.99) as usize];
		q.block(v(0., top - 0.086, 0.), v(2. * a, 0.172, 2. * b), POST);
		q.giwa(Vec3::Y * top, 2. * a + 0.94, 2. * b + 0.97, 1.46, tile);
	}
}

pub(super) fn fit(q: &mut Quarter, p: &HollowPlan, id: HollowRoom) {
	let h = p.home(id);
	let k = p.hash(id);
	let usage = rooms::program(p, id);
	rooms::furnish(q, p, id, usage);
	if usage == rooms::Program::Chamber {
		return;
	}
	// Flush pin inlays on the counter edge. No additional light source.
	if k.unit(925) < 0.61 {
		let x = -h.side * (h.a - 0.14 - 0.73);
		let len = (h.b * 2. - 1.24).min(3.6) - 0.02;
		q.group(Detail::Fittings, |q| {
			q.block(v(x, 0.88, 0.), v(0.013, 0.026, len), RIM);
			for i in 0..9 {
				q.ball(
					v(x + 0.009 * h.side, 0.88, -0.56 + i as f32 * 0.081),
					v(0.009, 0.011, 0.014),
					IVORY,
				);
			}
		});
	}
}

fn passage(q: &mut Quarter, a: Home, b: Home, kind: Court) {
	let start = a.back();
	let end = b.back();
	let d = end - start;
	let len = d.length();
	let garden = kind == Court::Garden;
	q.section(start.midpoint(end), d.x.atan2(d.z), |q| {
		let width = if garden { 2.69 } else { 2.13 };
		let high = kind.high();
		if high {
			q.block(v(0., -0.098, 0.), v(width, 0.196, len + 0.02), WOOD);
		} else {
			q.block(
				v(0., -0.047, 0.),
				v(width, 0.116, len + 0.25),
				Finish::StreetFlags.tint(0xb29a76),
			);
		}
		for s in [-1., 1.] {
			let x = s * (width * 0.5 - 0.07);
			if kind.covered() || high {
				let top = if kind.covered() { 2.33 } else { 1.02 };
				for z in [-len * 0.38, len * 0.38] {
					let low = if high { -EAVES } else { 0. };
					q.block(v(x, (top + low) * 0.5, z), v(0.13, top - low, 0.156), POST);
					if high {
						q.beam(v(x, -1.16, z), v(x, -0.18, z * 0.21), 0.103, POST);
					}
				}
				q.block(
					v(x, 0.41, 0.),
					v(0.111, 0.82, len),
					if garden { wood(0x815535) } else { Finish::WornLime.tint(0xd1b187) },
				);
				q.block(v(x, 0.87, 0.), v(0.19, 0.106, len + 0.07), POST);
				if kind.covered() {
					q.block(v(x, 2.14, 0.), v(0.19, 0.188, len + 0.03), POST);
					for i in -3..=3 {
						q.block(
							v(x, 1.54, len * i as f32 / 8.),
							v(0.071, 1.17, 0.056),
							wood(0x845635),
						);
					}
					q.block(v(x, 1.89, 0.), v(0.083, 0.063, len), POST);
					q.block(v(x, 1.98, 0.), v(0.056, 0.135, len), matte(0xe8cf98));
				}
			}
			if kind == Court::Yard || garden {
				let x = if garden { s * 0.934 } else { s * 1.32 };
				let n = (len * 0.58).min(1.57);
				let p = v(x, 0.235, 0.);
				let planted = s > 0.;
				q.batter(p, v(0.47, 0.47, n), 0.91, if planted { glaze(0x6c644b) } else { POST });
				q.block(
					p + Vec3::Y * 0.234,
					v(0.49, 0.062, n + 0.07),
					if planted { matte(0x4e3629) } else { WOOD },
				);
				if planted {
					for i in -3..=3 {
						let leaf = p + v(0., 0.39 + 0.09 * (i as f32).cos(), n * i as f32 * 0.127);
						q.foliage(
							leaf,
							v(0.21, 0.31, 0.19),
							Quat::from_rotation_z(i as f32 * 0.55),
							if i % 2 == 0 { 0x70804b } else { 0x35543a },
						);
						q.ball(leaf + v(0.065, 0.21, 0.), Vec3::splat(0.064), matte(0xea9352));
					}
				}
			}
		}
		if kind.covered() {
			q.block(v(0., 2.298, 0.), v(width + 0.48, 0.148, len + 0.02), POST);
			q.block(v(0., 2.411, 0.), v(width + 0.57, 0.09, len + 0.02), TILE);
			for i in -2..=2 {
				q.block(v(0., 2.18, len * i as f32 / 5.), v(width + 0.22, 0.117, 0.094), POST);
			}
			if kind == Court::Workshop {
				let bench = v(-0.725, 0.385, 0.);
				q.block(bench, v(0.446, 0.77, len * 0.56), POST);
				q.block(bench + Vec3::Y * 0.407, v(0.51, 0.06, len * 0.61), WOOD);
				q.section(bench + Vec3::Y * 0.437, FRAC_PI_2, |q| {
					shop::stock(q, Vec3::ZERO, 2, SeededHash::new(len.to_bits()))
				});
			}
		}
	});
}

fn views(q: &mut Quarter, p: &HollowPlan) {
	for kind in [Court::Gallery, Court::Yard, Court::Workshop, Court::Garden] {
		let i = (0usize..14).find(|&i| p.chime.unwrap().courts[i] == kind).unwrap();
		let j = i / 2 * 6 + i % 2 * 2 + 1;
		let (a, b) = (p.homes[j], p.homes[j + 1]);
		let name = match kind {
			Court::Gallery => "gallery",
			Court::Workshop => "shared-work",
			Court::Yard => "back-yard",
			_ => "high-garden",
		};
		let y = if kind.high() { EAVES } else { 0.034 };
		q.view(name, a.world(-0.67, y + 1.62, a.b - 0.72), b.back() + Vec3::Y * 1.17, 1.42);
		if kind != Court::Gallery {
			continue;
		}
		q.view(
			"hollow-shop",
			a.world(0., 1.654, -a.b + 0.5),
			a.world(-a.a + 0.52, 1.21, 0.71),
			1.43,
		);
		q.view(
			"hollow-stair",
			a.world(a.a - 0.595, 1.654, -a.b + 0.5),
			a.world(a.a - 0.595, 2.32, a.b),
			1.36,
		);
		q.view(
			"hollow-home",
			a.world(-0.67, EAVES + 1.62, -a.b + 0.495),
			a.world(-1.12, EAVES + 1.08, a.b - 0.24),
			1.41,
		);
		q.view(
			"neighbor",
			b.world(-0.67, EAVES + 1.62, b.b - 0.63),
			b.world(-0.67, EAVES + 1.17, -b.b),
			1.36,
		);
		q.view(
			"side-street",
			a.back().midpoint(b.back()) + v(0., -1.2, -2.96),
			a.back().midpoint(b.back()) + Vec3::Y * 0.42,
			1.49,
		);
	}
	rooms::views(q, p);
	if let Some(id) = p.rooms().find(|&id| {
		p.hash(id).unit(925) < 0.61
			&& !stall(p, id)
			&& rooms::program(p, id) != rooms::Program::Chamber
	}) {
		let a = p.home(id);
		q.view("inlay", a.world(-0.44, 1.21, -1.23), a.world(-a.a + 0.88, 0.95, -0.09), 1.17);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::quarters::survey::Survey;
	fn survey(seed: u32) -> [usize; 8] {
		let mut q = Quarter::generate(QuarterKind::OldCity, seed);
		let mut market = crate::development::old_city_market::lanes::local(seed).unwrap();
		let p = q.hollow.take().unwrap();
		let pattern = p.chime.unwrap();
		pattern.arrange(&mut market);
		let mut squares = 0;
		for r in 0..7 {
			for j in 0..2 {
				squares += usize::from(pattern.square(r, j));
			}
		}
		assert_eq!(p.rooms().count(), 42 - 2 * squares - usize::from(pattern.fork.is_some()));
		let mut counts = [0; 8];
		counts[7] = squares;
		for id in p.rooms() {
			let home = p.home(id);
			let near = p.select(home.at + Vec3::Y * 1.62, &[]);
			assert!(near.contains(&id) && near.len() <= HollowPlan::LIMIT);
			q.parts.extend(p.detail(id).parts);
			counts[0] += usize::from(home.lofts(p.hash(id)).0);
			counts[1] += usize::from(stall(&p, id));
		}
		let map = Survey::new(q.parts);
		for shot in &q.views {
			if matches!(
				shot.name,
				"climb" | "turn" | "descent" | "fork" | "orchard" | "kitchen" | "merchant"
			) {
				assert!(
					map.step(shot.eye - Vec3::Y * 1.62).is_some(),
					"seed {seed} obstructed {}",
					shot.name
				);
			}
		}
		let line = |a: Vec3, b: Vec3| {
			let mut last = a;
			let n = (a.distance(b) / 0.055).ceil().max(1.) as usize;
			for j in 0..=n {
				let next = a.lerp(b, j as f32 / n as f32).with_y(last.y);
				last = map.step(next).unwrap_or_else(|| {
					eprintln!("seed {seed} from {a:?} to {b:?} at {next:?}");
					map.probe(next);
					panic!("blocked")
				});
			}
			assert!((last.y - b.y).abs() < 0.06, "{seed} {last:?} expected {b:?}");
		};
		let route = |points: &[Vec3]| {
			for pair in points.windows(2) {
				line(pair[0], pair[1]);
				line(pair[1], pair[0]);
			}
		};
		for r in market.corridors() {
			let mut path: Vec<_> =
				r.path.iter().zip(&r.levels).map(|(at, y)| v(at.x, *y, at.y)).collect();
			// The tread nose straddles the landing boundary. Probe inside both flats.
			path[1].z -= 0.08;
			path[2].z += 0.08;
			route(&path);
		}
		for id in p.rooms() {
			let h = p.home(id);
			let z = 0.495 - h.b;
			let lane = p.home(HollowRoom(id.0 ^ 1));
			let i = id.0 as usize;
			let mid = if pattern.island(i) {
				h.at - Vec3::X * SPLIT
			} else {
				h.at.midpoint(lane.at).with_z(market.nodes[i / 6].position.y)
			};
			let foot = h.world(0., 0.034, z);
			let shop = h.world(-0.67, 0.034, z);
			let back = h.world(-0.67, 0.034, h.b - 0.57);
			route(&[mid, h.world(0., 0., -h.b - 1.16), foot, shop, back]);
			if pattern.island(i) {
				route(&[back, h.back(), h.back().with_x(h.at.x + SPLIT), h.at + Vec3::X * SPLIT]);
			}
			let home = h.world(-0.67, EAVES, z);
			if h.lofts(p.hash(id)).0 > 0 {
				let x = h.a - 0.595;
				let turn = h.b - 0.48;
				route(&[
					foot,
					h.world(x, 0.034, z),
					h.world(x, EAVES / 2., turn),
					h.world(x - 0.965, EAVES / 2., turn),
					h.world(x - 0.965, EAVES, z),
					home,
					h.world(-0.67, EAVES, h.b - 1.41),
				]);
			}
			if let Some(Exit::Court(to)) = h.alley {
				let other = p.home(to);
				assert_eq!(other.raised, h.raised);
				assert!(matches!(other.alley,Some(Exit::Court(t)) if t==id));
				route(&[if h.raised { home } else { shop }, h.back()]);
				if to.0 > id.0 {
					route(&[h.back(), other.back()]);
					if pattern.house(i) {
						let door = h.back() - Vec3::Y * EAVES;
						let rear = other.back() - Vec3::Y * EAVES;
						route(&[back, door, rear, other.world(-0.67, 0.034, other.b - 0.57)]);
					}
					counts[match pattern.courts[i / 6 * 2 + (i % 6 - 1) / 2] {
						Court::Gallery => 2,
						Court::Workshop => 3,
						Court::Yard => 4,
						Court::Garden => 5,
						Court::House => 6,
						_ => unreachable!(),
					}] += 1;
				}
			}
		}
		assert_eq!(
			p.connections(),
			(0, counts[2] + counts[5] + counts[6], counts[3] + counts[4] + counts[6])
		);
		let lane_at = |row: usize, j: usize| {
			let i = row * 6 + 2 * j;
			p.homes[i].at.midpoint(p.homes[i + 1].at).with_z(market.nodes[row].position.y)
		};
		for r in 0..7 {
			for bay in 0..2 {
				if pattern.square(r, bay) {
					route(&[lane_at(r, bay), lane_at(r, bay + 1)]);
				}
			}
		}
		let view = |name| q.views.iter().find(|v| v.name == name).unwrap().eye - Vec3::Y * 1.62;
		let low = view("bell-foot");
		let far = view("bell-turn");
		let top = view("bell-landing");
		let bell = view("bell-walk");
		let lane = lane_at(pattern.bell, pattern.lane);
		let start = lane.with_z(low.z - 2.29);
		route(&[lane, start, low.with_z(start.z), low, far, far.with_x(top.x), top, bell]);
		let rear = bell + Vec3::Z * 8.4;
		route(&[
			bell,
			bell - Vec3::X * 5.,
			rear - Vec3::X * 5.,
			rear,
			rear + Vec3::X * 5.,
			bell + Vec3::X * 5.,
			bell,
		]);
		route(&[start, start + Vec3::Z * 12.]);
		counts
	}
	#[test]
	fn chime_crosses_the_households_and_reaches_the_bell() {
		for seed in [0, 1, 17, 28, 73, 102, 389] {
			let counts = survey(seed);
			assert!(counts[2..6].iter().all(|n| *n > 0));
		}
	}
	#[test]
	#[ignore = "Walk every Dusk Chime address and belfry"]
	fn chime_corpus() {
		let mut totals = [0; 8];
		for seed in 0..512 {
			let counts = survey(seed);
			eprintln!("chime {seed} {counts:?}");
			for (n, c) in totals.iter_mut().zip(counts) {
				*n += c;
			}
		}
		eprintln!("lofts,stalls,galleries,workshops,yards,gardens,compounds,squares {totals:?}");
	}
}
