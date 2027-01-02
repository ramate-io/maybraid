//! Shared frontage and market furnishings. A street can carry many lots at
//! different elevations without a separate scene root per dwelling.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarketSquare {
	Wholesale,
	Cloth,
	Food,
}

impl MarketSquare {
	pub(super) fn build(self, q: &mut Quarter) {
		// Keep both axes open. Each half-square can host a different trade.
		q.block(v(0., -0.32, 0.), v(98., 0.72, 30.), FLAGS);
		for z in [-5., 5.] {
			q.block(v(0., 0.044, z), v(98., 0.026, 0.3), tile(0x347573));
		}
		for side in [-1., 1.] {
			for end in [-1., 1.] {
				let yaw = if end > 0. { 0. } else { PI };
				q.section(v(side * 34., 0.05, end * 9.5), FRAC_PI_2, garden);
				q.section(v(side * 8., 0.05, end * 10.), yaw, lantern);
				for i in 0..3 {
					let x = side * (13. + 5.2 * i as f32);
					q.section(v(x, 0.05, end * 10.), yaw, |q| match self {
						Self::Cloth => textiles::rack(q, [0x9b3855, 0x197d79, 0xe4ae51][i]),
						Self::Food => bazaar::booth_front(q, SeededHash::new(31 + i as u32), i),
						Self::Wholesale if i == 1 && side < 0. && end > 0. => commons::armillary(q),
						Self::Wholesale if i == 1 => fountain(q),
						Self::Wholesale => bench(q),
					});
				}
			}
		}
		for side in [-1., 1.] {
			q.court_walks.push(
				[
					(7., 3.),
					(15., 3.),
					(24., 3.),
					(30., 3.),
					(30., -3.),
					(24., -3.),
					(20., -3.),
					(15., -3.),
					(10., -3.),
					(7., -3.),
				]
				.map(|(x, z)| v(side * x, 0.04, z)),
			);
		}
	}
}

/// Local +Z points away from the street. A zero-storey lot is a public stop.
#[derive(Clone, Copy, Debug)]
pub struct Frontage {
	pub at: Vec3,
	pub yaw: f32,
	pub seed: u32,
	pub levels: u32,
	pub setback: f32,
	pub trade: MarketSquare,
}

impl Frontage {
	pub(super) fn build(self, q: &mut Quarter) {
		let h = SeededHash::new(self.seed);
		q.lowest_floor = q.lowest_floor.min(self.at.y - 1.);
		q.section(self.at, self.yaw, |q| {
			let depth = self.setback + 5.;
			// The back of each house bears on its own short terrace. The
			// narrow entry walk meets the sloping road at the lot center.
			q.block(v(0., -0.91, 0.), v(10., 1.82, 10.), ashlar(0xa78562));
			q.block(v(0., -0.46, 5. - depth * 0.5), v(2.8, 0.92, depth), FLAGS);
			let trade = self.seed % 4;
			if self.levels == 0 {
				if self.seed.is_multiple_of(3) {
					fountain(q);
				} else {
					match self.trade {
						MarketSquare::Cloth => textiles::rack(q, 0x39799b),
						_ => bazaar::booth_front(q, h, trade as usize),
					}
				}
				for x in [-3.8, 3.8] {
					let tree = q.point(v(x, 0., 2.));
					q.trees.push(tree);
				}
			} else if self.levels == 1 {
				houses::build(q, h, 8.4, 8.2, trade, houses::Style::at(h, 0, 1., 0.), false);
				q.group(Detail::Fittings, |q| shop::fit(q, h, 8.4, 8.2, trade));
			} else {
				tenement(q, h, trade, self.levels);
			}
			let verge = v(4., 0., -self.setback + 1.9);
			if h.unit(49) < 0.27 {
				q.section(verge, 0., lantern);
			} else if h.unit(64) < 0.47 {
				let tree = q.point(verge);
				q.trees.push(tree);
			}
		});
	}
}

impl Quarter {
	/// Pitched road slabs in the cell's frame. Overlap the bevels so a
	/// walker crosses a change of grade without encountering an open seam.
	pub fn pave_avenue(&mut self, path: &[Vec3], half_width: f32) {
		use bevy_math::Vec3Swizzles;
		for [a, b] in path.array_windows() {
			let d = *b - *a;
			if d.xz().length_squared() < 0.01 {
				continue;
			}
			let r = Quat::from_rotation_y(d.x.atan2(d.z))
				* Quat::from_rotation_x(-d.y.atan2(d.xz().length()));
			let mid = a.midpoint(*b);
			self.lowest_floor = self.lowest_floor.min(a.y.min(b.y) - 1.);
			let len = d.length() + 0.38;
			self.rot(mid - r * Vec3::Y * 0.62, v(2. * half_width, 1.24, len), r, FLAGS);
			for side in [-1., 1.] {
				self.rot(
					mid + r * v(side * (half_width - 0.19), 0., 0.),
					v(0.32, 0.04, len),
					r,
					flagstone(0x986546),
				);
			}
		}
	}
}
