//! Set out the crossing and its two approaches on the same five-metre
//! grid as the trusses. The two flights climb from opposite ends.
use super::*;
const RISE: f32 = 3.78;
pub(super) struct Plan {
	pub bays: u32,
	pub cross: u32,
	pub freight: u32,
	pub side: f32,
	span: f32,
}
impl Plan {
	pub fn new(seed: u32) -> Self {
		let h = SeededHash::new(seed);
		let bays = 7 + 2 * ((h.unit(17) * 2.99) as u32);
		let cross = bays / 2 + (h.unit(18) * 2.99) as u32 - 1;
		let side = if h.unit(19) < 0.5 { -1. } else { 1. };
		let offset = if bays > 7 && h.unit(20) < 0.5 { 3 } else { 2 };
		let freight = (cross as i32 - offset * side as i32) as u32;
		Self { bays, cross, freight, side, span: if h.unit(21) < 0.5 { 5.4 } else { 8.5 } }
	}
	pub fn z(&self) -> f32 {
		(self.cross as f32 - (self.bays / 2) as f32) * 5.
	}
	pub fn build(&self, q: &mut Quarter) {
		q.section(Vec3::Z * self.z(), 0., |q| {
			let y = RISE;
			q.landings.push(Landing {
				at: q.origin,
				rotation: q.rotation,
				level: 0,
				levels: 2,
				rise: RISE,
				stairs: Stairs::Crossing,
			});
			q.block(v(0., y - 0.14, 0.), v(27., 0.28, 4.04), wood(0x995536));
			for s in [-1., 1.] {
				q.section(Vec3::ZERO, if s < 0. { PI } else { 0. }, |q| {
					stair(q);
					// The opposite edge of the bridge has a single unbroken rail.
					rail(q, -8.3, 4.48);
					rail(q, 6.52, 8.3);
					for z in [-1.95, 1.95] {
						q.block(v(10.8, y - 0.27, z), v(5.9, 0.46, 0.17), IRON);
						for x in [8.45, 13.29] {
							q.beam(v(x, y - 0.52, z), v(x, 7.23 - (x - 10.) * 0.25, z), 0.16, IRON);
							q.cylinder(v(x, y + 0.89, z), 0.15, 0.17, RUST);
						}
					}
					q.section(v(8.42, y, 0.), 0., |q| office(q, s == self.side));
				});
			}
			q.section(vec3(18.5 * self.side, 0., 0.), self.side * FRAC_PI_2, |q| {
				shed(q, self.span);
				q.view("iron-loading", v(-1.25, 1.63, 9.82), v(0., 2., -6.), 1.25);
			});
			q.view("iron-stair", v(5.48, 1.62, 11.3), v(5.5, 4.53, 0.), 1.27);
			q.view("iron-bridge", v(-4., y + 1.62, 1.2), v(3.5, y + 0.97, -2.1), 1.35);
			q.view(
				"iron-office",
				v(self.side * 8.77, y + 1.61, 1.38),
				v(self.side * 11.95, y + 1.11, -0.74),
				1.31,
			);
			q.view("iron-crossing", v(-self.side * 16., 1.62, 0.), v(0., 2., 0.), 1.23);
		});
	}
}
fn rail(q: &mut Quarter, a: f32, b: f32) {
	let n = ((b - a) / 1.85).ceil() as i32;
	for k in 0..=n {
		let x = a + (b - a) * k as f32 / n as f32;
		q.block(v(x, RISE + 0.51, 1.95), v(0.072, 1.12, 0.08), IRON);
	}
	for (dy, t, c) in [(0.28, 0.11, COPPER), (0.64, 0.07, IRON), (1.04, 0.102, RUST)] {
		q.block(v((a + b) * 0.5, RISE + dy, 1.95), v(b - a, t, 0.1), c);
	}
	q.block(v(0., RISE - 0.24, 1.95), v(16.7, 0.42, 0.19), IRON);
}
fn stair(q: &mut Quarter) {
	let step = |i: f32| v(5.5, (i + 1.) * RISE / 21., 2.22 + (20. - i) * 0.40);
	for i in 0..21 {
		q.block(
			step(i as f32) - Vec3::Y * 0.103,
			v(1.94, 0.206, 0.40),
			if i % 7 == 0 { RUST } else { flagstone(0xc99265) },
		);
	}
	for s in [-1., 1.] {
		let at = |i| step(i) + Vec3::X * s * 0.93;
		for i in [0., 5., 10., 15., 20.] {
			q.beam(at(i) - Vec3::Y * 0.2, at(i) + Vec3::Y * 0.94, 0.065, IRON);
		}
		for (dy, w, c) in [(-0.22, 0.23, IRON), (0.93, 0.098, RUST)] {
			q.beam(at(0.) + Vec3::Y * dy, at(20.) + Vec3::Y * dy, w, c);
		}
	}
}
fn office(q: &mut Quarter, dispatch: bool) {
	// A slot to the loading floor sits below the copper roof.
	q.block(v(2.52, 2.58, 0.), v(5.18, 0.13, 4.), wood(0x583a31));
	q.block(v(4.97, 1.28, 0.), v(0.18, 2.56, 3.97), COPPER);
	for s in [-1., 1.] {
		let z = s * 1.91;
		q.block(v(2.46, 0.46, z), v(4.94, 0.92, 0.16), IRON);
		q.block(v(2.46, 0.94, z), v(4.96, 0.07, 0.26), RUST);
		for i in 0..6 {
			q.block(v(i as f32 * 0.96, 1.74, z), v(0.06, 1.68, 0.11), COPPER);
		}
		q.block(v(0., 1.29, s * 1.51), v(0.18, 2.58, 0.82), wood(0x76452e));
	}
	q.group(Detail::Workroom, |q| {
		q.light(v(2.4, 2.08, 0.), 0xffda99, 2300., 4.);
		q.block(v(2.42, 2.44, 0.), v(2.66, 0.06, 0.12), glow(0xffe1aa));
		q.block(
			v(2., 0.016, 0.),
			v(3.6, 0.032, 2.82),
			cloth(if dispatch { 0x833c31 } else { 0x316463 }),
		);
		q.section(v(2.54, 0., -0.93), 0., |q| {
			furniture::table(q);
			if dispatch {
				furniture::scrolls(q)
			} else {
				furniture::meal(q)
			}
		});
		q.block(v(4.4, 0.29, 0.8), v(0.72, 0.58, 1.64), wood(0x784835));
		q.block(v(4.4, 0.62, 0.8), v(0.74, 0.12, 1.64), cloth(BONE));
	});
}
fn shed(q: &mut Quarter, span: f32) {
	q.block(v(0., -0.14, 4.6), v(span * 2., 0.28, 9.8), flagstone(0xb88c67));
	for s in [-1., 1.] {
		let x = s * (span - 0.4);
		q.rot(
			v(s * span * 0.5, 5.49, 4.65),
			v(span + 0.42, 0.17, 10.1),
			Quat::from_rotation_z(-s * 0.17),
			COPPER,
		);
		for z in [0.48, 4.6, 8.82] {
			q.block(v(x, 2.5, z), v(0.22, 5., 0.22), IRON);
			q.batter(v(x, 0.61, z), v(0.91, 1.22, 0.91), 0.72, ashlar(0x9c644b));
			q.beam(v(x, 4.8, z), v(0., 5.36 + span * 0.085, z), 0.17, IRON);
		}
		q.section(v(x - s * 1.6, 0., 4.38), 0., |q| {
			q.block(v(0., 0.26, 0.), v(1.8, 0.52, 6.6), wood(0x834e33));
			for j in -1..=1 {
				let at = v(0., 0.52, 2.09 * j as f32);
				if s < 0. {
					q.block(at + Vec3::Y * 0.56, v(1.55, 1.12, 1.63), cloth(0x984436));
					q.block(at + Vec3::Y * 0.57, v(0.14, 1.15, 1.65), cloth(BONE));
				} else {
					q.cone(at + Vec3::Y * 0.73, 0.69, 0.55, 1.46, wood(0xb5764b));
					q.cylinder(at + Vec3::Y * 1.39, 0.61, 0.12, IRON);
				}
			}
		});
	}
	q.block(v(0., 5.5 + span * 0.085, 4.6), v(0.43, 0.25, 10.25), RUST);
}
#[cfg(test)]
mod tests {
	use super::*;
	use crate::quarters::survey::Survey;
	fn check(seed: u32) {
		let plan = Plan::new(seed);
		let market = Quarter::generate(QuarterKind::IronHall, seed);
		let survey = Survey::new(market.parts);
		let path = |points: &[Vec3]| {
			let mut foot = points[0];
			for &end in &points[1..] {
				let count = (foot.distance(end) / 0.09).ceil() as usize;
				let start = foot;
				for k in 1..=count {
					let next = start.lerp(end, k as f32 / count as f32).with_y(foot.y);
					foot = survey.step(next).unwrap_or_else(|| {
						survey.probe(next);
						panic!("seed {seed} toward {end:?}")
					});
				}
				assert!(
					(foot.y - end.y).abs() < 0.065,
					"seed {seed} ends at {foot:?} aiming at {end:?}"
				);
			}
		};
		let cz = plan.z();
		let reach = plan.bays as f32 * 2.5 - 1.;
		path(&[v(0., 0., reach), v(0., 0., -reach)]);
		path(&[v(-18., 0., cz), v(18., 0., cz), v(28. * plan.side, 0., cz)]);
		for s in [-1., 1.] {
			let p = |x, y, z| v(s * x, y, cz + s * z);
			let mut stairs = [
				p(0., 0., 11.1),
				p(5.5, 0., 11.1),
				p(5.5, RISE, 0.),
				p(0., RISE, 0.),
				p(10.9, RISE, 0.55),
			];
			path(&stairs);
			stairs.reverse();
			path(&stairs);
			path(&[v(s * 10.6, 0., reach), v(s * 10.6, 0., -reach)]);
		}
		let freight = (plan.freight as f32 - (plan.bays / 2) as f32) * 5.;
		path(&[v(0., 0., freight), v(plan.side * 18., 0., freight)]);
	}
	#[test]
	fn iron_routes() {
		// All combinations of length, raised crossing, side and shed depth.
		let mut seen = std::collections::HashSet::new();
		for seed in 0..512 {
			let p = Plan::new(seed);
			if seen.insert((p.bays, p.cross, p.freight, p.side > 0., p.span > 6.)) {
				check(seed);
			}
		}
		assert_eq!(seen.len(), 60);
	}
}
