use super::*;

#[derive(Clone, Copy)]
pub(super) struct Wing {
	pub x: f32,
	pub courts: [f32; 2],
	pub west: bool,
	pub kiln: bool,
}
impl Wing {
	pub fn new(h: &SeededHash, i: u32) -> Self {
		let k = 64 * i;
		let kiln = h.unit(k + 16) > 0.5;
		Self {
			kiln,
			x: 28. + 1.15 * h.unit(k + 2),
			courts: [
				8.8 + 6. * h.unit(k + 3),
				if kiln { -9. - 2.6 * h.unit(k + 4) } else { -12. - 6. * h.unit(k + 4) },
			],
			west: i == 0,
		}
	}
}

pub(super) fn build(q: &mut Quarter, plan: Plan) {
	let h = SeededHash::new(plan.seed);
	lower::build(q, plan);
	for wing in plan.wings {
		let s = if wing.west { -1. } else { 1. };
		let x = wing.x * s;
		let k = if wing.west { 0 } else { 45 };
		if wing.kiln {
			q.section(v(x, 0., -24.44), s * FRAC_PI_2, |q| workshop(q, s));
		} else {
			q.section(v(x, 0., -27.8), 0., reflecting_pool);
		}
		for (i, z) in wing.courts.into_iter().enumerate() {
			let archive = (i == 0) == (s == plan.hand);
			q.section(v(x, 0., z), if i == 0 { PI } else { 0. }, |q| room(q, archive));
			if archive && wing.west {
				let sign = if i == 0 { -1. } else { 1. };
				q.view(
					"eclipse-library",
					v(x + 1.16, 1.62, z + sign * 3.7),
					v(x - 1.3, 2.18, z - sign * 1.1),
					1.32,
				);
			}
		}
		// A transverse street runs below each stair into a pair of
		// courts. Enter either from the street or the outer garden walk.
		for dz in [-2.1, 2.1] {
			q.block(v(24.6 * s, 0.014, dz), v(24., 0.036, 0.28), tessera(0x235753));
		}
		for j in 0..6 {
			let z = 21. - j as f32 * 9.;
			let p = v(s * 37.9, 0., z);
			q.cylinder(p + Vec3::Y * 0.25, 1.47, 0.5, CHALK);
			q.cylinder(p + Vec3::Y * 0.51, 1.32, 0.09, INK);
			q.trees.push(q.point(p + Vec3::Y * 0.54));
		}
		for (i, (px, z)) in [(18.4, 16.9), (18.64, -24.65)].into_iter().enumerate() {
			let height = [34., 52., 58., 42.][i] + (h.unit(k + 10 + i as u32) - 0.5) * 12.;
			q.section(v(px * s, 0., z), s * (0.04 + i as f32 * 0.09), |q| fin(q, s, height));
		}
		q.section(v(s * 12.2, 0., 17.05), 0., |q| fin(q, s, 17.7));
		for i in 0..4 {
			let x = s * (9.4 + i as f32 * 7.9);
			q.batter(v(x, -6.3, 26.17), v(3.46, 12.64, 3.11), 0.56, INK);
			q.block(v(x, -1.7, 27.19), v(1.7, 0.39, 0.71), GOLD);
		}
		for (y, mat) in [(-1.1, WHITE), (-2.13, COPPER), (-2.8, INK)] {
			q.block(
				v(22.65 * s, y, 26.1),
				v(34.75, if mat == COPPER { 0.21 } else { 0.94 }, 0.57),
				mat,
			);
		}
		for j in 0..3 {
			let p = v(s * (11.7 + 3.65 * j as f32), 0., 21.4);
			q.cone(p + Vec3::Y * 0.42, 1.15, 1.49, 0.84, INK);
			q.cylinder(p + Vec3::Y * 0.85, 1.53, 0.12, COPPER);
			q.trees.push(q.point(p + Vec3::Y * 0.91));
		}
		q.block(v(s * 13., 0.11, 24.), v(14., 0.22, 2.1), WHITE);
		q.block(v(s * 13., 0.24, 24.), v(13.7, 0.062, 1.77), Finish::Pool.tint(0x356463));
		for (p, size) in [
			(v(s * 39.75, 0.53, -3.), v(0.46, 1.06, 58.)),
			(v(s * 20., 0.53, -31.78), v(40., 1.06, 0.44)),
			(v(s * 22.7, 0.53, 25.78), v(34.6, 1.06, 0.44)),
		] {
			q.block(p, size, INK);
			q.block(p + Vec3::Y * 0.54, size * v(1., 0.085, 1.), COPPER);
		}
	}
	bridge(q, plan.split);
	q.view("eclipse-passage", v(10., 1.65, 0.), v(26., 2., 0.), 1.26);
	q.view("eclipse-garden", v(-36.4, 1.65, -22.7), v(-30., 4., -8.), 1.32);
	q.view("eclipse-court", v(36.2, 1.62, 1.), v(17., 5., -3.), 1.32);
}

fn fin(q: &mut Quarter, s: f32, h: f32) {
	// The two stone blades split above a single dark root. Copper
	// on the inner arrises catches the low sun between the blades.
	q.batter(v(0., h * 0.25, 0.), v(4.74, h * 0.5, 5.29), 0.73, INK);
	for i in [-1., 1.] {
		let turn = Quat::from_rotation_z(-s * 0.17 - i * 0.047);
		let p = v(i * 1.02, -0.08, -s * i * 0.65) + turn * Vec3::Y * h * 0.5;
		q.instance(
			Form::Shard,
			p,
			v(2.69, h * (1. + 0.09 * i * s), 3.25),
			turn,
			if i == s { INK } else { WHITE },
		);
		q.instance(
			Form::Shard,
			p + turn * v(-i * 0.79, h * 0.043, 0.96),
			v(0.42, h * 1.08, 1.36),
			turn,
			GOLD,
		);
	}
}

fn room(q: &mut Quarter, archive: bool) {
	let dye = if archive { 0x8d3930 } else { 0x145863 };
	// Covered room with a double entrance and slits to the planted walk.
	q.block(v(0., 6.83, 0.), v(12.17, 0.21, 11.71), COPPER);
	q.block(v(0., 7.11, 0.), v(11.94, 0.38, 11.5), INK);
	q.block(v(0., 6.4, 0.), v(11.91, 0.72, 11.54), CHALK);
	q.block(v(0., 5.98, 0.), v(11.6, 0.19, 11.38), INK);
	for s in [-1., 1.] {
		q.block(v(s * 3.77, 2.97, 5.), v(3.79, 5.94, 0.68), CHALK);
		q.block(v(s * 4.89, 2.97, -5.), v(1.52, 5.94, 0.68), CHALK);
		for z in [-3.34, 3.34] {
			q.block(v(s * 5.29, 2.97, z), v(0.74, 5.94, 2.87), WHITE);
			q.block(v(s * 5.29, 5.4, z), v(1., 0.12, 2.95), COPPER);
		}
		q.arc(
			v(s * 5.28, 2.86, 0.),
			v(2.21, 2.59, 0.84),
			Quat::from_rotation_y(FRAC_PI_2),
			180,
			81,
			INK,
		);
		q.block(v(s * 5.29, 5.67, 0.), v(0.74, 0.59, 4.06), CHALK);
		q.arc_sail(
			v(s * 3., 8.56, 5.6),
			v(s * 3., 11.88, -5.52),
			5.89,
			1.91,
			Finish::Sailcloth.tint(dye),
		);
		for (y, z) in [(11.88, -5.52), (8.56, 5.6)] {
			q.beam(v(s * 5.88, 6.97, z), v(s * 5.88, y + 0.58, z), 0.17, INK);
			q.beam(v(0., y, z), v(s * 5.88, y, z), 0.14, COPPER);
		}
	}
	q.arc(v(0., 2.93, 5.), v(2.22, 2.69, 0.8), Quat::IDENTITY, 180, 83, INK);
	for i in -4..=4 {
		q.block(
			v(i as f32 * 0.92, 3., -5.),
			v(0.41, 6., 0.87),
			if i % 2 == 0 { JADE } else { CHALK },
		);
	}
}
pub(super) fn furnish(q: &mut Quarter, archive: bool, side: f32) {
	let dye = if archive { 0x8d3930 } else { 0x145863 };
	q.group(Detail::Hall, |q| {
		q.block(v(0., 0.017, -2.71), v(8.57, 0.038, 3.58), cloth(dye));
		for z in [-4.38, -1.04] {
			q.block(v(0., 0.044, z), v(8.46, 0.02, 0.12), cloth(0xe6af61));
		}
		for x in [-2.31, 2.31] {
			q.section(v(x, 0.04, -2.82), 0., |q| {
				furniture::table(q);
				q.group(Detail::Workroom, |q| {
					if archive {
						furniture::scrolls(q)
					} else {
						furniture::meal(q)
					}
				});
				q.block(v(0., 0.22, 1.19), v(2.85, 0.44, 0.56), wood(0x805238));
				q.block(v(0., 0.48, 1.19), v(2.87, 0.11, 0.58), cloth(0xc58d49));
			});
			q.beam(v(x, 5.99, -2.82), v(x, 3.34, -2.82), 0.066, GOLD);
			q.ball(v(x, 3.08, -2.82), v(0.21, 0.48, 0.21), LIGHT);
		}
		if archive {
			q.section(v(side * 3.29, 0., 3.91), 0., |q| {
				for i in 0..5 {
					let y = 0.45 + 0.49 * i as f32;
					q.block(v(0., y, 0.), v(2.76, 0.12, 0.82), wood(0x844331));
					for j in 0..6 {
						q.rot(
							v(-1.01 + j as f32 * 0.41, y + 0.23, 0.),
							v(0.31, 0.31, 0.8),
							Quat::IDENTITY,
							if (i + j) % 3 == 0 { INK } else { CHALK },
						);
					}
				}
				for x in [-1.38, 1.38] {
					q.block(v(x, 1.46, 0.), v(0.15, 2.92, 0.84), wood(0x624333));
				}
			});
		}
	});
}

fn bridge(q: &mut Quarter, split: bool) {
	if split {
		for z in [30., 52.] {
			q.block(v(0., -0.57, z), v(10.8, 1.14, 8.), WHITE);
		}
		for side in [-1., 1.] {
			q.block(v(3.43 * side, -0.57, 41.), v(3.94, 1.14, 14.), flagstone(0xba9f77));
			lower::rail(q, v(side * 1.48, 0., 34.), v(side * 1.48, 0., 48.));
		}
	} else {
		q.block(v(0., -0.57, 41.), v(10.8, 1.14, 30.), flagstone(0xba9f77));
	}
	q.block(v(0., -5., 62.), v(15., 10., 12.), basalt(0x68514d));
	for i in 0..34 {
		q.block(
			v(0., -0.17 - i as f32 * 0.18, 68.175 + i as f32 * 0.35),
			v(7., 0.34, 0.352),
			flagstone(0xb99970),
		);
	}
	for s in [-1., 1.] {
		let x = s * 5.18;
		q.block(v(x, 0.38, 41.), v(0.42, 0.76, 30.), INK);
		q.block(v(x, 0.88, 41.), v(0.45, 0.24, 30.), WHITE);
		q.block(v(x, 1.02, 41.), v(0.49, 0.085, 30.), GOLD);
		q.arc(
			v(x, -12., 41.),
			v(15.3, 11.03, 0.86),
			Quat::from_rotation_y(FRAC_PI_2),
			180,
			90,
			WHITE,
		);
		q.block(v(s * 2.22, 0.021, 39.4), v(0.65, 0.044, 43.7), tessera(0x216169));
		q.block(v(s * 1.85, 0.04, 39.4), v(0.078, 0.047, 43.7), GOLD);
		for i in 0..7 {
			let z = 26.47 + i as f32 * 4.86;
			let h = 1.6 + (6 - i) as f32 * 0.36;
			let d = 2. + 10. * ((z - 41.) / 15.).powi(2);
			q.block(v(x, -d * 0.5, z), v(0.71, d, 0.65), CHALK);
			q.instance(
				Form::Shard,
				v(x, 0.52 * h, z),
				v(0.72, h, 0.7),
				Quat::from_rotation_z(-s * 0.1),
				INK,
			);
			q.block(v(x - s * 0.37, 0.49 * h, z), v(0.095, 0.8 * h, 0.094), LIGHT);
		}
	}
}

// A free-standing kiln or an open water garden terminates each walk.
// The working tables flank the line from the garden to the firebox.
fn workshop(q: &mut Quarter, side: f32) {
	q.block(v(0., 5.34, 1.5), v(10.72, 0.44, 7.7), INK);
	q.block(v(0., 5.62, 1.5), v(10.75, 0.17, 7.75), COPPER);
	let clay = Finish::Cast.tint(0x994331);
	q.cone(v(0., 1.92, -3.), 2.53, 2.12, 3.84, clay);
	q.cone(v(0., 4.96, -3.), 2.16, 0.89, 2.25, clay);
	q.cone(v(0., 9.41, -3.), 0.89, 0.58, 6.82, INK);
	for y in [6.51, 11.79, 12.83] {
		q.cylinder(v(0., y, -3.), if y < 7. { 0.96 } else { 0.74 }, 0.29, COPPER);
	}
	q.arc(v(0., 0.42, -0.68), v(1.31, 1.83, 0.89), Quat::IDENTITY, 180, 66, INK);
	q.arc(v(0., 0.42, -0.51), v(0.88, 1.23, 0.37), Quat::IDENTITY, 180, 3, LIGHT);
	for s in [-1., 1.] {
		for z in [-1.81, 4.86] {
			q.batter(v(s * 4.85, 2.6, z), v(0.77, 5.2, 0.86), 0.69, CHALK);
		}
		q.section(v(s * 2.81, 0., 2.), FRAC_PI_2, |q| {
			furniture::table(q);
			q.group(Detail::Workroom, |q| {
				for i in 0..4 {
					let mat = [INK, GOLD, JADE, WHITE][i];
					let p = v(i as f32 * 0.8 - 1.16, 0.97, 0.);
					q.cone(p + Vec3::Y * 0.13, 0.23, 0.35, 0.26, mat);
					q.cylinder(p + Vec3::Y * 0.27, 0.29, 0.034, clay);
					for j in 0..4 {
						q.block(
							p + v((j % 2) as f32 * 0.19 - 0.1, 0.34, (j / 2) as f32 * 0.19 - 0.1),
							v(0.16, 0.1, 0.16),
							mat,
						);
					}
				}
			});
		});
	}
	q.view(
		if side < 0. { "eclipse-west-kiln" } else { "eclipse-east-kiln" },
		v(-0.74, 1.63, 4.82),
		v(0.57, 1.93, 0.),
		1.34,
	);
}

fn reflecting_pool(q: &mut Quarter) {
	q.block(v(0., 0.17, 0.), v(9.8, 0.34, 4.46), CHALK);
	q.block(v(0., 0.36, 0.), v(9.33, 0.06, 4.01), Finish::Pool.tint(0x1d5d61));
	for s in [-1., 1.] {
		q.block(v(5.48 * s, 0.26, 0.), v(0.97, 0.52, 4.5), wood(0x824328));
		q.batter(v(3.65 * s, 1.82, 0.), v(0.87, 3.64, 1.03), 0.66, INK);
	}
	q.arc_sail(v(-3.66, 3.64, 0.), v(3.66, 3.64, 0.), 3.45, 1., Finish::Sailcloth.tint(0x8c3834));
}
