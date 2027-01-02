//! A market's side streets. Each court has a shop lane along the hall,
//! a cross street at its entrance and, on deeper plots, a residential mews.
use super::*;
mod commons;
pub(super) mod crown;
pub use commons::{Commons, Verge};
mod green;
mod street;
use bevy_math::{vec3 as v, Rect, Vec2};
pub use green::Promenade;
pub use street::{Frontage, MarketSquare};

const CEDAR: u32 = wood(0x754233);
const BRONZE: u32 = brass(0xc59053);
const INK: u32 = alloy(0x263d40);
const CURB: u32 = basalt(0x625650);
const FLAGS: u32 = Finish::MarketFlags.tint(0xd0ac7e);

mod outlying;
pub use outlying::{Outbuilding, Outlying};

/// Each plot has a local address relative to its market.
/// Step a roadside porch to the height of its own turnoff on the ramp.
#[derive(Debug, Clone, Copy)]
pub enum MarketPlot {
	Commons(Commons),
	HallApron { yaw: f32 },
	Verge(Verge),
	Square(MarketSquare),
	Front(Frontage),
	Court(MarketCourt),
	Green(MarketCourt),
	Outlying(Outlying),
	Landing { porch: Vec3, side: f32, seed: u32 },
	Crown(CrownInfill),
}

impl MarketPlot {
	pub fn build(self, q: &mut Quarter, iron: bool) {
		match self {
			Self::Square(square) => square.build(q),
			Self::Commons(plot) => plot.build(q),
			Self::HallApron { yaw } => q.section(Vec3::ZERO, yaw, commons::hall_apron),
			Self::Verge(plot) => plot.build(q),
			Self::Front(front) => front.build(q),
			Self::Court(plot) => plot.frontage(q, iron),
			Self::Green(plot) => plot.green(q),
			Self::Outlying(plot) => plot.build(q),
			Self::Crown(plot) => plot.build(q),
			Self::Landing { porch, side, seed } => {
				let h = SeededHash::new(seed);
				q.section(porch, side * FRAC_PI_2, |q| {
					// Stone retaining plinth and a narrow crossing to the grade.
					q.block(v(0., -3.2, 0.), v(10.2, 6.4, 11.8), ashlar(0x967158));
					q.block(v(0., -0.12, -8.1), v(1.62, 0.24, 4.65), FLAGS);
					q.section(v(0., 0., 0.86), 0., |q| {
						if h.unit(311) < 0.29 {
							q.section(v(0., 0., -2.), PI, |q| {
								bazaar::booth_front(q, h, (seed % 3) as usize)
							});
							q.section(v(0., 0., 1.9), 0., bench);
							for x in [-2.8, 2.8] {
								let tree = q.point(v(x, 0., 2.8));
								q.trees.push(tree);
							}
						} else {
							let trade = seed % 4;
							houses::build(
								q,
								h,
								8.6,
								8.3,
								trade,
								houses::Style::at(h, 0, side, 0.),
								false,
							);
							q.group(Detail::Fittings, |q| shop::fit(q, h, 8.6, 8.3, trade));
						}
					});
					q.section(v(3., 0., -5.), 0., lantern);
					// The outer retaining wall follows each individual landing.
					green::wall(q, v(-5., 0., 5.65), v(5., 0., 5.65), 1.15);
					q.section(v(-3.65, 0., -4.7), 0., green::planter);
				});
			}
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarketCourt {
	signs: Vec2,
	deep: bool,
	seed: u32,
}

impl MarketCourt {
	pub fn new(signs: Vec2, deep: bool, seed: u32) -> Self {
		let index = u32::from(signs.x > 0.) + 2 * u32::from(signs.y > 0.);
		Self { signs, deep, seed: seed.wrapping_add(7919 * (1 + index)) }
	}

	fn setback(self) -> f32 {
		let h = SeededHash::new(self.seed);
		if h.unit(601) < 0.38 {
			10. + 4. * h.unit(603)
		} else {
			2.5 * h.unit(604)
		}
	}

	fn edge(self) -> f32 {
		if self.deep {
			66. + self.setback()
		} else {
			49.
		}
	}

	pub fn bounds(self) -> Rect {
		Rect::from_corners(
			self.signs * Vec2::new(31., 0.),
			self.signs * Vec2::new(self.edge(), 42.),
		)
	}

	pub fn build(self, q: &mut Quarter) {
		self.frontage(q, q.overhang.is_none());
	}

	fn frontage(self, q: &mut Quarter, iron: bool) {
		let h = SeededHash::new(self.seed);
		let side = self.signs.x;
		let end = self.signs.y;
		let at = |x, y, z| v(side * x, y, end * z);
		let edge = self.edge();
		// Keep the crossing open along the full width of the market entrance.
		// The center paving is slightly proud of this lateral street.
		q.block(at(15.5, -0.19, 39.95), v(31., 0.4, 4.1), FLAGS);
		q.block(at((31. + edge) * 0.5, -0.385, 21.), v(edge - 31., 0.8, 42.), flagstone(0xb39372));
		q.block(at(34.5, 0.012, 21.), v(4.8, 0.03, 42.), FLAGS);
		for x in [32.2, 36.8] {
			q.block(at(x, 0.03, 19.), v(0.14, 0.022, 38.), tile(0x376458));
		}
		let yaw = if end > 0. { 0. } else { PI };
		if iron {
			// Iron Hall's apron leaves room for an open-air produce market.
			for i in 0..3 {
				let z = if i == 1 { 34.6 } else { 35. };
				q.section(at(8. + i as f32 * 5.15, -0.03, z), yaw, |q| {
					bazaar::booth_front(q, h, self.seed as usize + i);
				});
			}
		} else {
			// The Bourse extends right to the street. Line the seam with
			// narrow seats, leaving its stair landings and nave clear.
			for x in [10., 15.] {
				q.section(at(x, 0.01, 38.4), yaw, bench);
			}
		}
		q.section(at(24., 0.01, 38.6), yaw, lantern);
		// An open bay between the two shop rows leads into the back court.
		let trade = self.seed % 4;
		for (i, z) in [5.8, 15.6, 30.6].into_iter().enumerate() {
			let lot = SeededHash::new(self.seed.wrapping_add(947 * i as u32));
			let depth = 8.1 + lot.unit(29);
			let style = houses::Style::at(lot, i, side * 43., end * z);
			q.section(at(43.2, 0.015, z), side * FRAC_PI_2, |q| {
				if i == 0 && lot.unit(51) < 0.64 {
					tenement(q, lot, trade, 3);
				} else {
					let goods = (trade + i as u32) % 4;
					houses::build(q, lot, 8.55, depth, goods, style, false);
					q.group(Detail::Fittings, |q| {
						if i == 1 {
							home(q);
						} else {
							shop::fit(q, lot, 8.55, depth, goods);
						}
					});
				}
			});
		}
		q.section(at(42., 0.015, 35.9), yaw, |q| bazaar::booth_front(q, h, trade as usize));
		if self.deep {
			let recess = self.setback();
			let high = (h.unit(804) * 2.99) as usize;
			for (i, z) in [6.2, 17.2, 30.6].into_iter().enumerate() {
				let lot = SeededHash::new(self.seed.wrapping_add(1627 * (i + 1) as u32));
				let floors = if i == high {
					3 + u32::from(lot.unit(27) > 0.6)
				} else {
					1 + u32::from(lot.unit(28) > 0.35)
				};
				let setback = if i == 2 { recess } else { recess * lot.unit(403) };
				q.section(at(60.3 + setback, 0.015, z), side * FRAC_PI_2, |q| {
					tenement(q, lot, (trade + i as u32) % 4, floors);
				});
			}
			if recess > 9. {
				// End the larger lane with a tree court between two returns.
				q.section(at(59.1, 0.015, 31.), yaw, garden);
				q.section(at(edge - 5.4, 0.015, 39.6), yaw, bench);
			}
			q.section(at(51.4, 0.015, 11.), yaw, garden);
			q.section(at(51.6, 0.015, 31.5), yaw, |q| {
				fountain(q);
				q.section(v(0., 0., 3.25), PI, bench);
			});
		}
		self.edge_gates(q);
		// Household members stop beside the stalls and doors. A shallow
		// terrace returns along the other side of the same lane.
		let turn = if self.deep { 54. } else { 36. };
		q.court_walks.push(
			[
				(8., 40.6),
				(22., 40.6),
				(33.5, 40.6),
				(33.5, 30.),
				(33.5, 22.8),
				(turn, 22.8),
				(turn, 29.),
				(turn, 39.3),
				(22., 39.3),
				(8., 39.3),
			]
			.map(|(x, z)| at(x, 0., z)),
		);
	}
}

fn home(q: &mut Quarter) {
	q.section(v(0., 0.09, 1.45), 0., |q| {
		furniture::table(q);
		furniture::benches(q);
		furniture::meal(q);
	});
	q.block(v(-3., 0.36, -1.1), v(1.6, 0.54, 2.65), CEDAR);
	q.block(v(-3., 0.69, -1.1), v(1.63, 0.13, 2.65), cloth(0x2a6864));
	q.block(v(-3., 0.82, -0.18), v(1.27, 0.19, 0.59), cloth(0xf0d9ad));
	q.block(v(3., 0.81, 0.), v(1.48, 1.45, 0.81), wood(0xb47844));
}

// The street dwelling is open, with enclosed upper apartments and galleries.
fn tenement(q: &mut Quarter, h: SeededHash, trade: u32, levels: u32) {
	let lime = [0xf1d6a9, 0xc57851, 0xd8ba8c, 0xc7d1bb][trade as usize];
	let trim = [0x265655, 0x792e30, 0x32506a, 0x5e3c38][trade as usize];
	let roof = 3.2 * levels as f32;
	q.block(v(0., 0.04, 0.), v(8.8, 0.08, 8.6), flagstone(0xc59b73));
	q.block(v(0., 1.6, 4.15), v(8.8, 3.2, 0.3), lime);
	for side in [-1., 1.] {
		q.block(v(side * 4.25, 1.6, 0.), v(0.3, 3.2, 8.6), lime);
		q.block(v(side * 2.8, 1.6, -4.1), v(3.2, 3.2, 0.4), lime);
		q.block(v(side * 1.17, 1.39, -4.3), v(0.21, 2.78, 0.32), CEDAR);
		q.block(v(side * 2.97, 1.68, -4.32), v(1.65, 1.38, 0.13), lacquer(trim));
	}
	q.block(v(0., 2.92, -4.14), v(2.6, 0.56, 0.4), CEDAR);
	q.group(Detail::Fittings, home);
	for level in 1..levels {
		let y = level as f32 * 3.2;
		q.block(v(0., y + 1.6, 0.), v(8.8, 3.2, 8.6), lime);
		q.block(v(0., y, -0.4), v(9.1, 0.23, 9.78), CEDAR);
		for sign in [-1., 1.] {
			for x in [-2.8, 0., 2.8] {
				q.block(v(x, y + 1.57, sign * 4.33), v(1.71, 2.02, 0.15), lacquer(trim));
				q.block(v(x, y + 1.57, sign * 4.41), v(1.4, 1.75, 0.08), glaze(0x314548));
				q.block(v(x, y + 1.57, sign * 4.49), v(0.09, 1.75, 0.14), BRONZE);
			}
			q.block(v(4.41 * sign, y + 1.57, 0.), v(0.18, 1.67, 2.5), lacquer(trim));
		}
		q.block(v(0., y + 0.54, -5.12), v(8.92, 1., 0.15), lacquer(trim));
		q.block(v(0., y + 1.06, -5.12), v(8.96, 0.12, 0.23), BRONZE);
		let x = h.unit(310 + level) * 5. - 2.5;
		q.block(v(x, y + 0.75, -5.23), v(1.61, 0.77, 0.06), cloth(0xe7b067));
	}
	q.block(v(0., roof, 0.), v(9.3, 0.36, 9.1), lacquer(trim));
	if levels < 3 {
		q.giwa(v(0., roof + 0.19, 0.), 9.45, 9.65, 1.81, trim);
	} else {
		for side in [-1., 1.] {
			q.block(v(0., roof + 0.49, side * 4.24), v(9., 0.77, 0.28), lime);
			q.block(v(side * 4.3, roof + 0.49, 0.), v(0.3, 0.77, 8.6), lime);
		}
		q.block(v(1.8, roof + 1.26, 1.), v(3.3, 2.4, 3.5), lime);
		q.block(v(1.8, roof + 2.5, 1.), v(3.7, 0.22, 3.9), lacquer(trim));
		q.cylinder(v(-2., roof + 1.23, 1.), 1.28, 2.35, alloy(0x568783));
		q.cone(v(-2., roof + 2.57, 1.), 1.5, 0.23, 0.71, BRONZE);
	}
}

fn bench(q: &mut Quarter) {
	for x in [-1., 1.] {
		q.block(v(x, 0.23, 0.), v(0.28, 0.46, 0.64), CURB);
	}
	q.block(v(0., 0.5, 0.), v(2.82, 0.12, 0.68), CEDAR);
	q.block(v(0., 0.87, -0.29), v(2.82, 0.63, 0.09), CEDAR);
}

fn lantern(q: &mut Quarter) {
	q.cylinder(Vec3::Y * 1.95, 0.115, 3.9, INK);
	q.cylinder(Vec3::Y * 0.32, 0.3, 0.64, CURB);
	q.cylinder(Vec3::Y * 4., 0.35, 0.85, glow(0xffc469));
	q.cone(Vec3::Y * 4.56, 0.55, 0.12, 0.4, BRONZE);
}

fn garden(q: &mut Quarter) {
	q.block(v(0., 0.18, 0.), v(3.25, 0.36, 12.), CURB);
	q.block(v(0., 0.36, 0.), v(2.95, 0.13, 11.7), matte(0x61743b));
	for side in [-1., 1.] {
		let tree = q.point(v(0., 0.43, side * 3.7));
		q.trees.push(tree);
		q.section(v(0., 0., side * 6.57), if side > 0. { 0. } else { PI }, bench);
	}
	for i in -3..=3 {
		q.ball(
			v(0.45 * (i as f32).sin(), 0.61, i as f32 * 1.42),
			v(0.97, 0.64, 0.91),
			matte(0x6d8c4c),
		);
	}
}

fn fountain(q: &mut Quarter) {
	q.cylinder(Vec3::Y * 0.31, 1.55, 0.62, ashlar(0xaf855e));
	q.cylinder(Vec3::Y * 0.62, 1.36, 0.08, Finish::Pool.tint(0x388987));
	q.cylinder(Vec3::Y * 1.18, 0.25, 1.27, BRONZE);
	q.cone(Vec3::Y * 1.75, 0.28, 0.81, 0.47, glaze(0x247573));
	q.ball(Vec3::Y * 2.12, Vec3::splat(0.23), BRONZE);
}
