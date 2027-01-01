//! Scattered working yards. Gravity stays vertical and pier lengths extend
//! below the low corner of each accepted site. Only the timber deck is level.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outbuilding {
	Cottage,
	HillHouse,
	Barn,
	Shelter,
	Tree,
}

impl Outbuilding {
	pub fn radius(self) -> f32 {
		match self {
			Self::Cottage => 7.8,
			Self::HillHouse => 7.3,
			Self::Barn => 7.6,
			Self::Shelter => 5.5,
			Self::Tree => 2.4,
		}
	}
	pub fn relief(self) -> f32 {
		match self {
			Self::Tree => 3.,
			Self::Cottage => 1.25,
			Self::HillHouse => 3.6,
			_ => 1.7,
		}
	}
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outlying {
	pub at: Vec3,
	pub yaw: f32,
	pub kind: Outbuilding,
	pub seed: u32,
}

impl Outlying {
	pub(super) fn build(self, q: &mut Quarter) {
		if self.kind == Outbuilding::Tree {
			q.trees.push(self.at);
			return;
		}
		q.lowest_floor = q.lowest_floor.min(self.at.y - self.kind.relief());
		let h = SeededHash::new(self.seed);
		let roof = [0x355854, 0x924931, 0x4e5e62, 0xa45735][self.seed as usize % 4];
		q.section(self.at, self.yaw, |q| {
			match self.kind {
				Outbuilding::Cottage => {
					q.block(v(0., -0.88, 0.), v(8.15, 1.76, 7.8), ashlar(0x886146));
					let style =
						if h.unit(221) < 0.42 { houses::Style::Ridge } else { houses::Style::Rain };
					houses::build(q, h, 8.2, 7.8, self.seed % 4, style, false);
					q.group(Detail::Fittings, home);
					// A porch and a descending run which can disappear into the hill.
					q.block(v(0., -0.13, -4.55), v(6.8, 0.28, 1.42), wood(0xae7750));
					for side in [-1., 1.] {
						q.block(v(side * 3., 0.31, -4.9), v(0.22, 4.4, 0.22), CEDAR);
						q.cylinder(v(side * 2.68, 1.89, -4.92), 0.19, 0.51, glow(0xffcc73));
					}
					q.rot(
						v(0., 2.48, -4.58),
						v(7.12, 0.16, 1.97),
						Quat::from_rotation_x(-0.28),
						glaze(roof),
					);
					for i in 0..8 {
						q.block(
							v(0., -0.11 - i as f32 * 0.165, -5.38 - 0.27 * i as f32),
							v(2.37, 0.25, 0.29),
							CURB,
						);
					}
				}
				Outbuilding::HillHouse => hill_house(q, h, roof),
				Outbuilding::Barn => barn(q, roof, h),
				Outbuilding::Shelter => shelter(q, roof),
				Outbuilding::Tree => unreachable!(),
			}
		});
	}
}

/// Keep the downhill side open between stone piers. The fitter turns the
/// veranda towards the high ground so the last step can meet the hillside.
fn hill_house(q: &mut Quarter, h: SeededHash, roof: u32) {
	let style = houses::Style::at(h, 0, h.unit(721) - 0.5, h.unit(722) * 30. - 18.);
	houses::build(q, h, 7.2, 6.2, h.seed % 4, style, false);
	q.block(v(0., -0.15, -0.64), v(7.28, 0.32, 7.62), wood(0x885136));
	for side in [-1., 1.] {
		let x = 3.14 * side;
		for z in [-4., -0.54, 2.72] {
			q.block(v(x, -2.05, z), v(0.64, 3.99, 0.64), ashlar(0x916b54));
			q.block(v(x, -0.49, z), v(0.86, 0.37, 0.86), CURB);
		}
		q.block(v(x, 1.21, -4.), v(0.2, 2.58, 0.2), CEDAR);
		q.block(v(2.26 * side, 0.88, -4.), v(1.93, 0.16, 0.19), CEDAR);
		q.block(v(1.38 * side, 0.43, -4.), v(0.16, 0.94, 0.19), CEDAR);
		q.cylinder(v(2.63 * side, 1.97, -4.), 0.18, 0.46, glow(0xffcb72));
	}
	q.rot(v(0., 2.58, -3.83), v(7.6, 0.17, 2.12), Quat::from_rotation_x(-0.22), glaze(roof));
	for i in 0..9 {
		q.block(v(0., -0.165 * (i as f32 + 1.), -4.55 - 0.28 * i as f32), v(2.46, 0.31, 0.3), CURB);
	}
}

fn barn(q: &mut Quarter, roof: u32, h: SeededHash) {
	// Open hay store with a high loft and exposed ridge trusses.
	let ochre = matte(0xd39a42);
	for side in [-1., 1.] {
		for z in [-3.4, 0., 3.4] {
			q.block(v(4.42 * side, 1.16, z), v(0.34, 6.66, 0.34), CEDAR);
			q.block(v(4.42 * side, -0.83, z), v(0.7, 2.34, 0.7), CURB);
		}
		q.block(v(4.42 * side, 4.2, 0.), v(0.52, 0.53, 8.34), CEDAR);
		q.rot(
			v(side * 2.61, 5.58, 0.),
			v(6.1, 0.29, 9.35),
			Quat::from_rotation_z(-side * 0.48),
			glaze(roof),
		);
		q.block(v(4.45 * side, 2.07, 0.), v(0.16, 3.8, 6.8), wood(0xb3794c));
		for i in -2..=2 {
			q.block(v(4.58 * side, 2.04, i as f32 * 1.2), v(0.16, 3.97, 0.15), CEDAR);
		}
	}
	q.block(v(0., 7., 0.), v(0.41, 0.38, 9.61), glaze(0x493e34));
	q.block(v(0., 3.26, 0.), v(9., 0.28, 7.01), wood(0xc28554));
	for z in [-3.53, 3.53] {
		for side in [-1., 1.] {
			q.beam(v(0., 6.74, z), v(4.48 * side, 4.27, z), 0.25, CEDAR);
			q.beam(v(0., 3.31, z), v(4.48 * side, 4.27, z), 0.19, CEDAR);
		}
		q.block(v(0., 4.94, z), v(0.27, 3.49, 0.27), CEDAR);
	}
	// Stock sits on raised skids. A central passage remains usable on raw ground.
	for side in [-1., 1.] {
		q.block(v(side * 2.83, -0.91, 0.), v(2.24, 1.95, 6.45), wood(0x865630));
		for i in 0..3 {
			let p = v(2.8 * side, 0.66, i as f32 * 2.04 - 2.03);
			q.block(p, v(1.94, 1.2, 1.9), ochre);
			if h.unit(401 + i) < 0.76 {
				q.block(p + Vec3::Y * 1.21, v(1.89, 1.2, 1.88), ochre);
			}
		}
	}
}

fn shelter(q: &mut Quarter, roof: u32) {
	for x in [-2.6, 2.6] {
		for z in [-1.92, 1.92] {
			q.block(v(x, 0.79, z), v(0.29, 6., 0.29), CEDAR);
			q.block(v(x, -0.81, z), v(0.64, 2.5, 0.64), CURB);
		}
		q.block(v(x, 3.59, 0.), v(0.34, 0.37, 5.2), wood(0xb57a45));
	}
	q.giwa(v(0., 3.79, 0.), 7.44, 6.05, 2.42, roof);
	q.cylinder(v(0., 2.94, 0.), 0.32, 1.41, glow(0xffda83));
	q.cylinder(v(0., -0.61, 0.), 1.52, 2.36, ashlar(0xb58259));
	q.cylinder(v(0., 0.63, 0.), 1.67, 0.23, CURB);
	q.cylinder(v(0., 0.75, 0.), 1.37, 0.04, Finish::Pool.tint(0x477e78));
}
