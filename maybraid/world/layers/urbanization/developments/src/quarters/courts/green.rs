//! A round common behind the shop lane. The lane enters between two
//! garden walls and branches around a raised well to five inward-facing doors.
use super::*;

const JADE: u32 = 0x26625c;
const CLAY: u32 = 0x9e4332;
const CREAM: u32 = 0xe7d0a0;
const PLINTH: u32 = ashlar(0x8f7160);

pub(super) fn wall(q: &mut Quarter, a: Vec3, b: Vec3, h: f32) {
	let d = b - a;
	q.section((a + b) * 0.5, d.x.atan2(d.z), |q| {
		let len = d.length() + 0.12;
		q.block(v(0., (h - 1.55) * 0.5, 0.), v(0.59, h + 1.55, len), PLINTH);
		q.block(v(0., h - 0.17, 0.), v(0.63, 0.18, len), CREAM);
		q.block(v(0., h + 0.05, 0.), v(0.78, 0.19, len), glaze(JADE));
		for t in [-0.5, 0.] {
			q.block(v(0., h * 0.5, t * len), v(0.85, h + 0.52, 0.84), PLINTH);
			q.block(v(0., h + 0.32, t * len), v(0.98, 0.18, 0.98), glaze(JADE));
		}
	});
}

pub(super) fn planter(q: &mut Quarter) {
	q.cylinder(v(0., 0.28, 0.), 0.96, 0.56, PLINTH);
	q.cylinder(v(0., 0.54, 0.), 0.8, 0.09, matte(0x637636));
	q.trees.push(q.point(v(0., 0.58, 0.)));
}

fn lookout(q: &mut Quarter, high: bool) {
	let y = if high { 6.3 } else { 3.2 };
	q.batter(v(0., y * 0.5 - 0.62, 0.), v(3.1, y + 1.24, 3.1), 0.82, PLINTH);
	q.block(v(0., y - 0.4, 0.), v(3.1, 0.57, 3.1), CREAM);
	q.block(v(0., y, 0.), v(3.36, 0.27, 3.36), CEDAR);
	for x in [-1.2, 1.2] {
		for z in [-1.2, 1.2] {
			q.block(v(x, y + 1.16, z), v(0.25, 2.32, 0.25), lacquer(CLAY));
		}
	}
	q.cylinder(v(0., y + 1.5, 0.), 0.44, 1.15, glow(0xffbf5e));
	q.block(v(0., y + 2.3, 0.), v(3.44, 0.32, 3.44), CEDAR);
	q.giwa(v(0., y + 2.46, 0.), 4.95, 4.95, 1.66, JADE);
	if high {
		q.block(v(0., y + 3.68, 0.), v(2.15, 1.3, 2.15), CREAM);
		q.giwa(v(0., y + 4.32, 0.), 3.6, 3.6, 1.48, JADE);
		q.cylinder(v(0., y + 6., 0.), 0.105, 1.65, BRONZE);
		q.ball(v(0., y + 6.72, 0.), Vec3::splat(0.25), BRONZE);
	}
}

impl MarketCourt {
	pub const GREEN_RADIUS: f32 = 19.5;

	pub fn green_center(self) -> Vec2 {
		self.signs * Vec2::new(self.edge() + 18., 21.)
	}

	pub(super) fn edge_gates(self, q: &mut Quarter) {
		let h = SeededHash::new(self.seed);
		let at = |z| v(self.signs.x * (self.edge() - 0.24), 0., self.signs.y * z);
		let height = if self.deep { 2.15 } else { 1.2 };
		// Both the side passage and the broad cross street stay open.
		wall(q, at(0.6), at(19.), height);
		wall(q, at(26.5), at(36.4), height);
		let post = at(36.4) - Vec3::X * self.signs.x * 1.14;
		q.section(post, 0., |q| lookout(q, h.unit(780) < 0.43));
		if self.deep && self.setback() > 9. {
			q.section(at(12.) - Vec3::X * self.signs.x * 2., 0., planter);
		}
	}

	pub(super) fn green(self, q: &mut Quarter) {
		let center = self.green_center();
		// Local +Z points out of the market. The raised stone rim follows
		// the same radius as the terrain plan, with a clear mouth toward -Z.
		q.section(v(center.x, 0., center.y), self.signs.x * FRAC_PI_2, |q| {
			let radial = |angle: f32, r: f32| v(angle.sin() * r, 0., angle.cos() * r);
			q.cylinder(v(0., -1.97, 0.), Self::GREEN_RADIUS, 4., PLINTH);
			q.cylinder(v(0., 0.022, 0.), 18.8, 0.04, flagstone(0xcaa479));
			// Contrasting annuli make the foot route legible from the street.
			for (i, (radius, finish)) in [
				(9.8, glaze(JADE)),
				(9.43, FLAGS),
				(5.05, tile(CLAY)),
				(4.68, glaze(JADE)),
				(4.32, flagstone(0xd5b682)),
			]
			.into_iter()
			.enumerate()
			{
				q.cylinder(v(0., 0.037 + 0.007 * i as f32, 0.), radius, 0.024, finish);
			}
			let step = TAU / 20.;
			for i in -8..8 {
				wall(q, radial(i as f32 * step, 19.), radial((i + 1) as f32 * step, 19.), 1.75);
			}
			for side in [-1., 1.] {
				let bend = radial(8. * side * step, 19.);
				wall(q, bend, v(5. * side, 0., -17.9), 1.3);
				q.section(radial(2.49 * side, 14.8), 0., planter);
				q.section(radial(2.1 * side, 9.4), 0., planter);
				q.section(v(4.2 * side, 0.05, -13.), 0., lantern);
				q.section(v(3.4 * side, 0.06, 0.), side * FRAC_PI_2, bench);
			}
			q.section(Vec3::Y * 0.08, 0., fountain);
			for i in 0..5 {
				let seed = self.seed.wrapping_add(1511 * (i + 1));
				let h = SeededHash::new(seed);
				let a = (i as f32 - 2.) * 0.91;
				let trade = seed % 4;
				q.section(radial(a, 13.8) + Vec3::Y * 0.05, a, |q| {
					if i == 2 {
						tenement(q, h, trade, 2);
					} else {
						let style = if h.unit(71) < 0.6 {
							houses::Style::Rain
						} else {
							houses::Style::Clock
						};
						houses::build(q, h, 7.55, 7.7, trade, style, false);
						q.group(Detail::Fittings, |q| shop::fit(q, h, 7.55, 7.7, trade));
					}
				});
			}
			// Residents approach together and separate at the well.
			q.court_walks.push(
				[
					(-1., -16.),
					(-4., -9.),
					(-7., -3.),
					(-7., 3.),
					(-4., 7.),
					(0., 7.5),
					(5., 6.),
					(7., 0.),
					(5., -7.),
					(1., -14.),
				]
				.map(|(x, z)| q.point(v(x, 0.04, z))),
			);
		});
	}
}

/// A closed circuit in settlement-local coordinates, with the two street
/// entrances cut through its end walls.
#[derive(Clone, Debug)]
pub struct Promenade {
	pub corners: Vec<Vec2>,
	pub entrances: Vec<(Vec2, Vec2)>,
}

fn gatehouse(q: &mut Quarter) {
	for side in [-1., 1.] {
		q.section(v(6.5 * side, 0., 0.), 0., |q| lookout(q, true));
		for z in [-1.55, 1.55] {
			q.block(v(4.53 * side, 3.05, z), v(0.67, 6.1, 0.67), lacquer(CLAY));
			q.block(v(4.53 * side, 0.56, z), v(1., 1.12, 1.), PLINTH);
			q.beam(v(4.5 * side, 4.1, z), v(2.45 * side, 6.05, z), 0.34, CEDAR);
			q.cylinder(v(3.05 * side, 4.83, z), 0.39, 0.93, glow(0xffac46));
		}
		q.cylinder(v(7.87 * side, 6.85, 0.), 0.095, 9.5, BRONZE);
		q.block(v(8.87 * side, 10.15, 0.), v(2.02, 2.52, 0.1), cloth(CLAY));
		q.block(v(8.87 * side, 10.15, 0.), v(1.44, 0.28, 0.14), cloth(0xffc367));
	}
	q.block(v(0., 6., 0.), v(11., 0.5, 3.98), CEDAR);
	q.block(v(0., 6.77, 0.), v(10., 1.04, 3.48), CREAM);
	q.giwa(v(0., 7.32, 0.), 12., 6., 2.25, JADE);
	for side in [-1., 1.] {
		q.block(v(0., 6.71, side * 1.78), v(3.82, 1.14, 0.14), lacquer(JADE));
		for x in [-1., 0., 1.] {
			q.rot(
				v(x, 6.71, side * 1.88),
				Vec3::new(0.46, 0.46, 0.09),
				Quat::from_rotation_z(PI * 0.25),
				BRONZE,
			);
		}
	}
}

impl Promenade {
	pub fn build(&self, q: &mut Quarter) {
		for &(a, gate) in &self.entrances {
			let d = gate - a;
			let len = d.length() + 5.;
			q.section(v(a.x, 0., a.y), d.x.atan2(d.y), |q| {
				q.block(v(0., -0.49, len * 0.5), v(6.15, 1., len), FLAGS);
				for side in [-1., 1.] {
					q.block(v(side * 2.93, 0.01, len * 0.5), v(0.23, 0.035, len), tile(JADE));
				}
			});
		}
		for (index, pair) in self.corners.windows(2).enumerate() {
			let a = pair[0];
			let d = pair[1] - a;
			let len = d.length();
			let u = d / len;
			// Vertices wind counterclockwise in XZ. Local +X is outside.
			let turn = d.x.atan2(d.y);
			q.section(v(a.x, 0., a.y), turn, |q| {
				q.block(v(0., -0.6, len * 0.5), v(6.8, 1.24, len + 0.08), flagstone(0xb69267));
				q.cylinder(v(0., -0.62, 0.), 3.43, 1.31, flagstone(0xb69267));
				q.block(v(-2.68, 0.025, len * 0.5), v(0.27, 0.024, len), tile(JADE));
				let gate = self.entrances.iter().find_map(|&(_, p)| {
					let t = (p - a).dot(u);
					(t > 0. && t < len && (p - a).perp_dot(u).abs() < 0.08).then_some(t)
				});
				if let Some(t) = gate {
					q.section(v(2.5, 0., t), FRAC_PI_2, gatehouse);
				}
				let span = |q: &mut Quarter, start: f32, end: f32| {
					if end <= start {
						return;
					}
					let count = ((end - start) / 9.).ceil() as usize;
					let step = (end - start) / count as f32;
					for n in 0..count {
						let z = start + n as f32 * step;
						wall(q, v(2.7, 0., z), v(2.7, 0., z + step), 3.7);
						q.block(v(2.7, 2.8, z + step * 0.5), v(0.63, 1.13, step - 0.72), CREAM);
						if step > 6. && n % 2 == 0 {
							q.section(v(-2.6, 0., z + step * 0.5), 0., planter);
						}
					}
				};
				if let Some(t) = gate {
					span(q, 0., t - 5.45);
					span(q, t + 5.45, len);
				} else {
					span(q, 0., len);
				}
				if len > 15. {
					q.section(v(2.3, 0., 0.), 0., |q| lookout(q, index % 3 == 0));
				}
			});
			// Join the outer faces across each turn.
			let prev = if index == 0 {
				self.corners[self.corners.len() - 2]
			} else {
				self.corners[index - 1]
			};
			let b = a - (a - prev).normalize().perp() * 2.7;
			let c = a - u.perp() * 2.7;
			if b.distance(c) > 0.05 {
				wall(q, v(b.x, 0., b.y), v(c.x, 0., c.y), 3.7);
			}
		}
	}
}
