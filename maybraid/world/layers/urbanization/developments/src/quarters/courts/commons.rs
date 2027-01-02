//! A walk around a well, shade pavilion or flower pool. The entrances,
//! supplied by the settlement, break the garden rim into usable bays.
use super::*;

#[derive(Clone, Copy, Debug)]
pub struct Commons {
	pub seed: u32,
	pub trade: MarketSquare,
	/// Unit vectors from the center toward the connected doors.
	pub gates: [Option<Vec2>; 4],
}

impl Commons {
	pub const RADIUS: f32 = 13.;

	pub(super) fn build(self, q: &mut Quarter) {
		let h = SeededHash::new(self.seed);
		let tile_color = match self.trade {
			MarketSquare::Wholesale => 0x2b756c,
			MarketSquare::Cloth => 0x74415d,
			MarketSquare::Food => 0xa05730,
		};
		let radial = |a: f32, r: f32| v(a.sin() * r, 0., a.cos() * r);
		q.cylinder(v(0., -1.48, 0.), Self::RADIUS, 3., CURB);
		for (i, (r, finish)) in [
			(12.7, FLAGS),
			(8.2, glaze(tile_color)),
			(7.85, flagstone(0xd9b583)),
			(4.55, tile(tile_color)),
			(4.26, FLAGS),
		]
		.into_iter()
		.enumerate()
		{
			q.cylinder(Vec3::Y * (0.019 + i as f32 * 0.009), r, 0.016, finish);
		}
		let style = (h.unit(78) * 3.) as u32;
		let landmark = h.unit(106);
		q.section(Vec3::Y * 0.065, 0., |q| match style {
			0 => {
				fountain(q);
				for x in [-2.25, 2.25] {
					for z in [-2.25, 2.25] {
						q.block(v(x, 2.1, z), v(0.26, 4.2, 0.26), CEDAR);
						q.cylinder(v(x, 0.32, z), 0.33, 0.64, CURB);
					}
				}
				q.block(v(0., 4.15, 0.), v(5.8, 0.32, 5.8), CEDAR);
				q.giwa(v(0., 4.31, 0.), 7.9, 7.9, 2.25, tile_color);
				q.cylinder(v(0., 6.8, 0.), 0.13, 1.2, BRONZE);
			}
			1 if landmark > 0.88 => armillary(q),
			1 if landmark > 0.76 => waystone(q, tile_color),
			1 => {
				q.cylinder(Vec3::Y * 0.25, 3.7, 0.5, ashlar(0xb38b69));
				q.cylinder(Vec3::Y * 0.5, 3.4, 0.05, Finish::Pool.tint(0x358486));
				q.section(Vec3::Y * 0.52, 0., green::planter);
				for i in 0..13 {
					let a = i as f32 * 2.4;
					let p = radial(a, 1.55 + h.unit(700 + i) * 1.39);
					q.cylinder(p + Vec3::Y * 0.54, 0.31, 0.04, matte(0x60804d));
					q.ball(p + Vec3::Y * 0.64, v(0.18, 0.15, 0.2), matte(0xffbfc1));
				}
			}
			_ => fountain(q),
		});
		// Orient the stalls and benches toward the walk. Reserve an entire
		// bay at each path mouth, including clearance for awnings.
		let start = h.unit(91) * TAU;
		for i in 0..10 {
			let a = start + i as f32 * TAU / 10.;
			let normal = Vec2::new(a.sin(), a.cos());
			if self.gates.iter().flatten().any(|g| g.dot(normal) > 0.89) {
				continue;
			}
			let at = radial(a, 10.45) + Vec3::Y * 0.028;
			q.section(at, a, |q| {
				if i % 2 == 0 {
					q.section(v(0., 0., 1.), 0., green::planter);
					q.section(v(0., 0., -0.82), PI, bench);
					for side in [-1., 1.] {
						q.ball(v(side * 1.74, 0.55, 0.95), v(0.93, 0.78, 0.84), matte(0x698747));
					}
				} else if style == 2 || i == 3 {
					bazaar::booth_front(
						q,
						SeededHash::new(self.seed.wrapping_add(i)),
						i as usize % 3,
					);
				} else {
					green::wall(q, v(-2.5, 0., 1.44), v(2.5, 0., 1.44), 0.6);
					q.section(v(-1.84, 0., 0.36), 0., lantern);
					q.section(v(0.48, 0., 0.3), PI, bench);
				}
			});
		}
		q.court_walks.push(std::array::from_fn(|i| {
			radial(start + i as f32 * TAU / 10., 6.2) + Vec3::Y * 0.05
		}));
	}
}

/// Keep both landmarks inside the central medallion of a commons.
/// The globe also fits between the two benches of a market bay.
pub(super) fn armillary(q: &mut Quarter) {
	let gold = brass(0xdca74c);
	for (y, r, h, c) in [
		(0.19, 2.34, 0.38, CURB),
		(0.51, 1.93, 0.26, FLAGS),
		(0.73, 1.68, 0.18, BRONZE),
		(1.75, 0.94, 1.9, glaze(0x215c5c)),
		(2.76, 1.36, 0.22, BRONZE),
	] {
		q.cylinder(Vec3::Y * y, r, h, c);
	}
	let hub = Vec3::Y * 5.;
	for (r, angle, tilt, color) in [
		(2.22, 0., FRAC_PI_2, BRONZE),
		(2.06, 1.2, FRAC_PI_2, gold),
		(1.86, 0., 0.49, glaze(0x3b8a87)),
		(1.49, 0., -0.66, gold),
	] {
		q.torus(hub, r, 0.099, Quat::from_rotation_y(angle) * Quat::from_rotation_x(tilt), color);
	}
	q.beam(hub - Vec3::Y * 2.3, hub + Vec3::Y * 2.6, 0.14, gold);
	q.ball(hub, Vec3::splat(0.78), gold);
	q.ball(hub + Vec3::Y * 2.64, Vec3::splat(0.23), gold);
}

fn waystone(q: &mut Quarter, color: u32) {
	for i in 0..3 {
		q.cylinder(
			Vec3::Y * (0.22 + 0.44 * i as f32),
			3.5 - 0.58 * i as f32,
			0.44,
			if i == 1 { CURB } else { FLAGS },
		);
	}
	q.batter(Vec3::Y * 5.32, v(3.1, 8., 3.1), 0.62, ashlar(0xe6c292));
	for i in 0..4 {
		q.section(Vec3::ZERO, i as f32 * FRAC_PI_2, |q| {
			for (w, offset, c) in [(0.93, 0., glaze(color)), (0.16, 0.05, BRONZE)] {
				q.rot(
					v(0., 5.32, 1.26 + offset),
					v(w, 7.96, 0.1),
					Quat::from_rotation_x(-0.074),
					c,
				);
			}
			q.torus(v(0., 7.74, 1.19), 0.59, 0.096, Quat::from_rotation_x(FRAC_PI_2), BRONZE);
		});
	}
	q.block(Vec3::Y * 9.42, v(2.8, 0.32, 2.8), CEDAR);
	q.giwa(Vec3::Y * 9.58, 4.6, 4.6, 1.56, color);
	q.ball(Vec3::Y * 11.28, Vec3::splat(0.4), BRONZE);
}

/// A small landing. Local -Z faces the path. Leave its front edge open
/// so a row of landings can serve as a continuous shaded walk.
#[derive(Clone, Copy, Debug)]
pub struct Verge {
	pub at: Vec3,
	pub yaw: f32,
	pub seed: u32,
}

impl Verge {
	pub(super) fn build(self, q: &mut Quarter) {
		let h = SeededHash::new(self.seed);
		q.lowest_floor = q.lowest_floor.min(self.at.y - 2.);
		q.section(self.at, self.yaw, |q| {
			let choice = h.unit(41);
			let planted = choice < 0.54;
			let floor = if planted { matte(0x758543) } else { flagstone(0xc69769) };
			q.block(v(0., -1.04, 0.), v(8.6, 2.08, 8.6), ashlar(0x89634d));
			q.block(v(0., 0., 0.), v(8.38, 0.052, 8.38), floor);
			q.block(v(0., 0.018, -3.12), v(8.55, 0.04, 2.25), FLAGS);
			q.block(v(0., -0.32, -4.72), v(2.4, 0.7, 1.58), FLAGS);
			if planted {
				green::wall(q, v(-4., 0., 3.74), v(4., 0., 3.74), 0.74);
				for x in [-2.65, 2.65] {
					q.trees.push(q.point(v(x, 0.04, 1.8)));
					q.ball(v(x, 0.57, 0.18), v(1.3, 0.93, 1.2), matte(0x52744b));
					for j in 0..4 {
						let p = v(x - 0.88 + j as f32 * 0.55, 0.6 + h.unit(211 + j) * 0.6, -0.66);
						q.ball(
							p,
							Vec3::splat(0.34),
							matte(if choice < 0.3 { 0xeeb2a9 } else { 0xf1d483 }),
						);
					}
				}
				q.section(v(0., 0.04, -0.92), PI, bench);
			} else if choice < 0.82 {
				let roof = if h.unit(7) < 0.6 { 0x2c7063 } else { 0xb15534 };
				for x in [-2.65, 2.65] {
					for z in [-1.28, 2.75] {
						q.block(v(x, 1.84, z), v(0.23, 3.68, 0.23), CEDAR);
						q.cylinder(v(x, 0.27, z), 0.28, 0.54, CURB);
					}
					q.section(v(x, 0.03, 0.74), -x.signum() * FRAC_PI_2, bench);
				}
				q.block(v(0., 3.74, 0.72), v(6.18, 0.28, 4.85), CEDAR);
				q.giwa(v(0., 3.87, 0.72), 7.76, 6.55, 1.75, roof);
				q.section(v(0., 0.03, 2.85), PI, bench);
				q.cylinder(v(0., 0.47, 0.7), 0.84, 0.9, ashlar(0xa17759));
			} else {
				q.section(v(0., 0.04, 0.83), 0., |q| {
					bazaar::booth_front(q, h, (self.seed % 3) as usize)
				});
				q.section(v(-3.33, 0., -1.3), 0., lantern);
				q.section(v(3.1, 0., 2.67), 0., green::planter);
			}
		});
	}
}

/// Wrap Ring Hall's smaller trading floor with a three-sided walk up to
/// the reserved edge. Leave the main stair and market entrance untouched.
pub(super) fn hall_apron(q: &mut Quarter) {
	let edge = QuarterKind::Halles.reservation() + Vec2::splat(0.5);
	// Both Ring styles share at least 57 x 65 m of finished floor.
	let inner = Vec2::new(28.25, 32.25);
	for side in [-1., 1.] {
		let x = side * (inner.x + edge.x) * 0.5;
		q.block(v(x, -0.49, 0.), v(edge.x - inner.x, 1., inner.y * 2.), FLAGS);
		q.block(v(side * (edge.x - 0.4), 0.011, 0.), v(0.23, 0.022, inner.y * 2.), tile(0x277569));
	}
	let z = -(inner.y + edge.y) * 0.5;
	q.block(v(0., -0.49, z), v(edge.x * 2., 1., edge.y - inner.y), FLAGS);
	q.block(v(0., 0.011, -edge.y + 0.4), v(edge.x * 2. - 0.6, 0.022, 0.23), tile(0x277569));
	for x in [-1., 1.] {
		q.block(
			v(x * (edge.x - 0.4), 0.011, z),
			v(0.23, 0.022, edge.y - inner.y - 0.6),
			tile(0x277569),
		);
	}
}
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn furnished_loop_and_entrances_stay_open() {
		for seed in (0..32).chain([u32::MAX]) {
			let h = SeededHash::new(seed);
			let gates = std::array::from_fn(|i| {
				let angle = TAU * (i as f32 + 0.28 * h.unit(i as u32)) / 4.;
				Some(Vec2::new(angle.sin(), angle.cos()))
			});
			let mut q = Quarter::default();
			Commons { seed, trade: MarketSquare::Wholesale, gates }.build(&mut q);
			let survey = survey::Survey::new(q.parts);
			for at in &q.court_walks {
				for i in 0..at.len() {
					for step in 0..12 {
						let p = at[i].lerp(at[(i + 1) % at.len()], step as f32 / 12.);
						assert!(
							survey.step(p).is_some(),
							"blocked resident walk for {seed} at {p:?}"
						);
					}
				}
			}
			for gate in gates.into_iter().flatten() {
				for step in 0..=26 {
					let p = gate * (6.2 + step as f32 * 0.25);
					assert!(
						survey.step(v(p.x, 0., p.y)).is_some(),
						"blocked entrance for {seed} at {p:?}"
					);
				}
			}
		}
	}
}
