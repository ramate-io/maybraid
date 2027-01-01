//! Interchangeable interiors. Keep the cross street at z=3.1 and
//! the annular gallery clear for every recipe.
use super::*;
use lower::rail;
use EclipseHall::*;
const MID: f32 = 4.32;
const HALF: f32 = 2.16;

pub(super) fn build(q: &mut Quarter, plan: Plan) {
	let (name, focus, eye, target) = match plan.hall {
		Sanctum => ("sanctum", "sanctum-basin", v(4.78, 1.64, 1.56), v(-1., 3.14, -7.)),
		Repository => {
			repository(q, plan);
			("repository", "repository-stacks", v(4.26, 5.96, -6.38), v(-3.4, 5.95, -8.67))
		}
		Garden => {
			garden(q, plan);
			("garden-hall", "garden-bridge", v(4.36, 3.79, -3.1), v(-2., 4.06, -5.4))
		}
		Assembly => {
			assembly(q, plan);
			("assembly", "assembly-floor", v(-0.3, -0.53, -6.8), v(0., 2.71, 4.5))
		}
		Reliquary => {
			reliquary(q, plan);
			(
				"reliquary",
				"reliquary-doors",
				v(-2.6 * plan.hand, 1.63, 7.42),
				v(2.48 * plan.hand, 2.59, 1.32),
			)
		}
	};
	q.view(name, v(0., 1.63, 11.83), v(0., 4.09, -4.5), 1.37);
	q.view(focus, eye, target, 1.36);
	q.view("eclipse-balcony", v(0., 13.46, 6.51), v(0., 0.63, -2.32), 1.38);
}

fn flight(q: &mut Quarter, x: f32, z: f32, y: f32, n: usize, width: f32) {
	for i in 0..n {
		let p = v(x, y + i as f32 * 0.18, z - 0.18 - 0.36 * i as f32);
		q.block(p, v(width, 0.36, 0.36), if i % 6 == 0 { WHITE } else { flagstone(0xb69679) });
		q.block(p + v(0., 0.17, 0.154), v(width, 0.026, 0.061), COPPER);
	}
	let a = v(x - x.signum() * (width * 0.5 - 0.04), y, z);
	rail(q, a, a + v(0., n as f32 * 0.18, -0.36 * n as f32));
}
fn terrace(q: &mut Quarter, w: f32, front: f32, back: f32, y: f32) {
	let z = (front + back) * 0.5;
	q.block(v(0., y - 0.21, z), v(w, 0.42, front - back), CHALK);
	q.block(v(0., y - 0.33, front), v(w, 0.13, 0.13), GOLD);
	for s in [-1., 1.] {
		q.cylinder(v(s * (w * 0.5 - 0.55), y * 0.5, z), 0.22, y, INK);
	}
}
fn repository(q: &mut Quarter, p: Plan) {
	// Full-height book wall in two tiers with an open reading bridge.
	terrace(q, 16.6, -6.24, -10.3, MID);
	for s in [-1., 1.] {
		flight(q, s * 4.32, 2.4, 0., 24, 2.25);
		rail(q, v(s * 3.19, MID, -6.24), v(0., MID, -6.24));
		rail(q, v(s * 5.48, MID, -6.24), v(s * 8.26, MID, -6.24));
		for y in [0., MID] {
			for i in 0..3 {
				let x = s * (1.31 + 2.63 * i as f32);
				q.block(v(x, y + 1.96, -9.79), v(2.62, 3.91, 0.69), wood(0x542e31));
				for side in [-1., 1.] {
					q.block(v(x + side * 1.24, y + 1.96, -9.32), v(0.09, 3.91, 0.29), GOLD);
				}
				q.block(v(x, y + 3.92, -9.49), v(2.64, 0.19, 1.12), INK);
			}
			q.block(v(s * 7.96, y + 1.89, -7.77), v(0.21, 3.78, 3.31), JADE);
			q.beam(v(s * 7.62, y + 3.94, -7.54), v(s * 7.62, y + 2.35, -7.54), 0.094, GOLD);
			q.ball(v(s * 7.62, y + 2.15, -7.54), v(0.21, 0.41, 0.21), LIGHT);
		}
	}
	q.light(v(0., 6.7, -7.21), 0xffcf81, 21000., 14.);
	q.view("eclipse-reading", v(0., 1.63, -2.), v(p.hand * 5., 1.57, -7.6), 1.36);
}

fn garden(q: &mut Quarter, p: Plan) {
	terrace(q, 14.3, -1.92, -4., HALF);
	terrace(q, 14.3, -8.32, -10.96, MID);
	for s in [-1., 1.] {
		flight(q, s * 4.32, 2.4, 0., 12, 2.25);
		flight(q, s * 4.32, -4., HALF, 12, 2.25);
		for (y, z) in [(HALF, -2.91), (MID, -9.63)] {
			let x = s * 6.12;
			q.cylinder(v(x, y + 0.32, z), 0.88, 0.64, JADE);
			q.cylinder(v(x, y + 0.65, z), 0.9, 0.09, COPPER);
			q.trees.push(q.point(v(x, y + 0.69, z)));
			q.beam(v(x, y + 0.33, z), v(x, 9.31, z), 0.073, GOLD);
		}
		let x = if s == p.hand { 2.15 } else { 2.53 };
		for (y, z) in [(0., 0.24), (MID, -10.12)] {
			let at = v(s * x, y, z);
			q.block(at + Vec3::Y * 0.28, v(1.25, 0.56, 1.42), JADE);
			q.trees.push(q.point(at + Vec3::Y * 0.56));
		}
		rail(q, v(s * 3.1, MID, -8.35), v(0., MID, -8.35));
		rail(q, v(s * 3.1, HALF, -1.94), v(0., HALF, -1.94));
	}
	// The spillway ends behind the lower crossing, with two narrow spouts.
	for j in 0..5 {
		let y = 0.54 + j as f32 * 0.81;
		let z = -4.48 - j as f32 * 0.87;
		q.block(v(0., y / 2., z), v(4.41, y, 0.96), JADE);
		q.block(v(0., y, z), v(4.31, 0.12, 0.94), Finish::Pool.tint(0x2e918d));
		for s in [-1., 1.] {
			q.block(v(s * 1.41, y - 0.36, z + 0.48), v(0.46, 0.81, 0.076), glaze(0x73d2cc));
		}
	}
	q.light(v(0., 6., -5.), 0x9cebd4, 31000., 14.);
	q.view("eclipse-garden-high", v(0., MID + 1.62, -9.43), v(0., 1.84, 0.), 1.3);
}

fn assembly(q: &mut Quarter, p: Plan) {
	// The orchestra sits below street grade. Two return stairs reach
	// the aisles behind the audience and pass below the private boxes.
	q.block(v(0., -2.32, -5.), v(11., 0.32, 10.), flagstone(0xa88061));
	let upholstery = cloth(if p.dark { 0x246a6d } else { 0x99383a });
	for i in 0..12 {
		let y = -0.18 * (i + 1) as f32;
		q.block(v(0., y - 0.16, -0.18 - i as f32 * 0.36), v(2.46, 0.32, 0.36), WHITE);
		for s in [-1., 1.] {
			q.block(v(s * (5.32 - i as f32 * 0.36), y - 0.16, -8.53), v(0.36, 0.32, 2.94), WHITE);
		}
	}
	for s in [-1., 1.] {
		for i in 0..6 {
			let z = -0.36 - i as f32 * 0.72;
			let y = -0.36 * i as f32;
			let at = v(s * 3.365, y, z);
			q.block(at - Vec3::Y * 1.09, v(4.27, 2.18, 0.72), CHALK);
			q.block(at + Vec3::Y * 0.093, v(4.21, 0.19, 0.58), upholstery);
			q.block(at + v(0., 0.27, 0.31), v(4.27, 0.54, 0.11), wood(0x653337));
		}
		q.block(v(s * 5.42, -1.09, -5.69), v(0.16, 2.18, 2.74), INK);
		flight(q, 9.11 * s, -1.32, 0., 12, 1.95);
		q.block(v(9.11 * s, 2.055, -7.42), v(2.3, 0.21, 3.56), CHALK);
		rail(q, v(s * 8., HALF, -5.68), v(s * 8., HALF, -9.18));
		q.block(v(s * 9.11, HALF + 0.31, -8.62), v(2.18, 0.62, 0.67), upholstery);
		q.cylinder(v(s * 9.11, 0.99, -8.62), 0.35, 1.98, INK);
	}
	q.block(v(0., -1.09, -10.09), v(11., 2.18, 0.18), INK);
	q.light(v(0., 1.33, -6.), 0xffbc74, 17000., 12.);
	q.view("eclipse-box", v(9.14, 3.78, -7.86), v(0., -0.43, -4.39), 1.33);
}

pub(super) fn gate(p: Plan, i: usize) -> (f32, f32) {
	let dx = 2.12 + SeededHash::new(p.seed).unit(230 + i as u32) * 0.83;
	(p.hand * if i == 1 { dx } else { -dx }, [9., 4.97, -1.03][i])
}
fn reliquary(q: &mut Quarter, p: Plan) {
	for i in 0..3 {
		let (x, z) = gate(p, i);
		for s in [-1., 1.] {
			let edge = x + 1.26 * s;
			let end = 5.97 * s;
			let mid = (edge + end) * 0.5;
			q.block(v(mid, 4.5, z), v((end - edge).abs(), 9., 0.74), INK);
			q.block(v(edge, 4.51, z), v(0.18, 9., 0.94), GOLD);
			q.block(
				v(mid, 3.43, z + 0.4),
				v((end - edge).abs() * 0.79, 5.98, 0.11),
				tessera(0x1a5659),
			);
			if s * x < 0. {
				let c = v(mid, 2.13, z + 0.87);
				q.batter(c - Vec3::Y * 1.22, v(1.23, 1.82, 1.01), 0.73, CHALK);
				q.instance(
					Form::Shard,
					c + Vec3::Y * 0.43,
					v(0.61, 1.36, 0.6),
					Quat::IDENTITY,
					if i == 1 { BLUE } else { LIGHT },
				);
				q.beam(c + Vec3::Y * 1.21, c + Vec3::Y * 6.75, 0.047, GOLD);
			}
		}
		q.block(v(x, 7.12, z), v(2.56, 3.8, 0.74), INK);
		q.arc(v(x, 3.97, z), v(1.27, 1.34, 0.95), Quat::IDENTITY, 180, 84, COPPER);
		q.light(v(x, 3.4, z + 0.95), 0xffaa68, 8500., 7.);
	}
}

pub(super) fn furnish(q: &mut Quarter, p: Plan) {
	match p.hall {
		Repository => {
			let h = SeededHash::new(p.seed);
			for (level, y) in [0., MID].into_iter().enumerate() {
				for i in 0..6 {
					let x = (i as f32 - 2.5) * 2.63;
					for j in 0..6 {
						let z = -9.23;
						let low = y + j as f32 * 0.61 + 0.12;
						q.block(v(x, low, z), v(2.51, 0.08, 0.54), wood(0x995235));
						for k in 0..5 {
							let t = h.unit(600 + level as u32 * 200 + i * 30 + j * 5 + k);
							q.block(
								v(x + (k as f32 - 2.) * 0.445, low + 0.27, z),
								v(0.37, 0.44, 0.49),
								if t < 0.65 {
									CHALK
								} else if t < 0.87 {
									JADE
								} else {
									COPPER
								},
							);
						}
					}
				}
				for s in [-1., 1.] {
					q.section(v(s * 6.52, y, -7.45), FRAC_PI_2, |q| {
						furniture::table(q);
						furniture::scrolls(q);
					});
				}
			}
		}
		Garden => {
			for s in [-1., 1.] {
				for i in 0..9 {
					let p = v(s * 2.62, 0., -4.36 - i as f32 * 0.45);
					let height = 0.58 + i as f32 * 0.31;
					q.cylinder(p + Vec3::Y * height * 0.5, 0.078, height, GOLD);
					q.ball(p + Vec3::Y * height, v(0.17, 0.21, 0.17), BLUE);
				}
			}
		}
		Assembly => {
			for s in [-1., 1.] {
				for i in 0..6 {
					for j in 0..3 {
						q.block(
							v(
								s * (2. + 1.35 * j as f32),
								0.2 - i as f32 * 0.36,
								-0.34 - i as f32 * 0.72,
							),
							v(0.083, 0.032, 0.54),
							GOLD,
						);
					}
				}
			}
		}
		Sanctum | Reliquary => {
			for i in 0..24 {
				let t = i as f32 * 15.;
				let p = v(0., 0.38, -6.) + polar(t, 3.24, 0.);
				q.cylinder(p, 0.13, 0.067, COPPER);
				q.ball(p + Vec3::Y * 0.074, v(0.064, 0.096, 0.064), LIGHT);
			}
		}
	}
}
