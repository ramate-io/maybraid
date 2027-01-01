//! High bays for loading below and rigging above. Open side doors link
//! selected pairs on both levels. Positive local X points away from the rail.
use super::*;
const BAY: [u32; 4] = [JADE, RUST, BRONZE, Finish::Enamel.tint(0x596590)];
fn trade(plan: &FoldPlan, t: u8, level: u8) -> usize {
	// Rotate the workshops as a group, so each bank has every service.
	let offset = (SeededHash::new(plan.seed).unit(800 + (t - 10) as u32 / 9) * 3.99) as usize;
	((t - 10) as usize + offset + 2 * level as usize) % 4
}
pub(super) fn linked(plan: &FoldPlan, t: u8, s: f32) -> bool {
	let i = (t - 10) % 9;
	let bank = (t - 10) / 9;
	let next = s * side(bank) < 0.;
	let edge = if next {
		i
	} else if i > 0 {
		i - 1
	} else {
		return false;
	};
	edge < 8 && plan.links[bank as usize] & (1 << edge) != 0
}
pub(super) fn hall(q: &mut Quarter, plan: &FoldPlan, t: u8) {
	let y = plan.height();
	let h = y + 8.1 + plan.hash(t).unit(43) * 6.;
	let trim = BAY[trade(plan, t, 0)];
	// The winding shaft is visible between the two crown forks.
	let shaft = Quat::from_rotation_x(FRAC_PI_2);
	q.instance(Form::Frustum(1000), v(-1.12, h + 2.36, 0.), v(1.71, 6.63, 1.71), shaft, INK);
	for z in [-2.94, 2.94] {
		q.torus(v(-1.12, h + 2.36, z), 1.78, 0.22, shaft, BRONZE);
	}
	q.block(v(5.84, h * 0.52, 0.), v(0.72, h * 0.96, 2.58), BLACK);
	q.block(v(6.23, h * 0.61, 0.), v(0.07, h * 0.7, 0.34), trim);
	q.block(v(5.79, y, 0.), v(0.34, 1.02, 12.94), trim);
	// The closed back stops at the drum. The open spars above carry
	// the return lines high over the warehouse.
	q.block(v(5.52, h * 0.5, 0.), v(0.36, h, 13.), INK);
	let high = 9.7 + plan.hash(t).unit(77) * 21.;
	for s in [-1., 1.] {
		let hinge = v(0., h - 0.58, s * 3.14);
		let size = v(1., if s > 0. { high } else { high * 0.74 }, 1.);
		for (skin, tint) in
			[(FoldSkin::Fork, trim), (FoldSkin::Cable, BRONZE), (FoldSkin::Rib, SHELL)]
		{
			shell(q, skin, hinge, size, tint);
		}
		let end = FoldSkin::Fork.section(0.94);
		q.beam(hinge + end[0].midpoint(end[2]) * size, v(-1.1, h + 2.36, s * 3.04), 0.135, BRONZE);
	}
	q.block(v(0., y - 0.21, 0.), v(11.4, 0.42, 13.), SILT);
	q.batter(v(0., h + 0.58, 0.), v(11.9, 1.16, 12.98), 0.9, BLACK);
	for s in [-1., 1.] {
		if linked(plan, t, s) {
			for x in [-3.6, 3.6] {
				q.block(v(x, h * 0.5, 6.39 * s), v(3.56, h, 0.22), INK);
			}
			for (lo, hi) in [(4., y), (y + 4., h)] {
				q.block(v(0., (lo + hi) * 0.5, 6.39 * s), v(3.64, hi - lo, 0.22), INK);
			}
		} else {
			q.block(v(0., h * 0.5, 6.39 * s), v(11.4, h, 0.22), INK);
		}
		q.block(v(-5.47, h * 0.5, 4.27 * s), v(0.46, h, 4.46), basalt(0x3d4047));
		q.batter(v(-5.89, h * 0.5, s * 4.96), v(1.48, h, 1.85), 0.55, BLACK);
		q.block(v(-5.78, h * 0.5, s * 2.26), v(0.3, h, 0.32), BRONZE);
		// Split fork of the winch above each stack.
		q.batter(v(-1.12, h + 1.45, s * 3.36), v(3.6, 2.91, 0.56), 0.56, trim);
		q.block(v(4.6, h * 0.5, s * 3.1), v(0.35, h, 0.34), BLACK);
	}
	for (level, (lo, hi)) in [(0., y), (y, h)].into_iter().enumerate() {
		let paint = BAY[trade(plan, t, level as u8)];
		q.block(v(-5.45, lo + 5.81, 0.), v(0.5, 1.82, 4.18), paint);
		q.block(v(-5.92, lo + 4.94, 0.), v(1.65, 0.28, 5.26), BRONZE);
		q.torus(v(-5.81, lo + 5.89, 0.), 0.63, 0.087, Quat::from_rotation_z(FRAC_PI_2), BRONZE);
		q.block(v(-5.84, lo + 5.89, 0.), v(0.13, 0.57, 0.57), LIGHT);
		// Leave a tall daylight slot above the lintel, behind the
		// return chains and the suspended cradle.
		let lift = lo + (hi - lo) * 0.63;
		q.batter(v(3.16, lift, 0.), v(3.11, 2.86, 4.85), 0.82, paint);
		q.block(v(3.16, lift - 1.49, 0.), v(3.91, 0.24, 5.34), BLACK);
		for s in [-1., 1.] {
			q.block(v(3.16, (hi + lift) * 0.5, s * 2.47), v(0.1, hi - lift, 0.1), BRONZE);
		}
		if level == 0 && t >= 19 {
			let name = ["fold-coils", "fold-sailmakers", "fold-dispatch", "fold-stores"]
				[trade(plan, t, 0)];
			if !q.views.iter().any(|w| w.name == name) {
				q.view(name, v(-4.65, 1.65, -0.65), v(1.4, 2.18, 1.13), 1.26);
			}
		}
	}
}
pub(super) fn fit(q: &mut Quarter, plan: &FoldPlan, id: FoldRoom) {
	let kind = trade(plan, id.tower, id.level);
	let paint = BAY[kind];
	q.group(Detail::Hall, |q| {
		q.light(v(0., 4.2, 0.), 0xffd2a3, 19000., 10.);
		for s in [-1., 1.] {
			q.block(v(0., 5.85, 3.4 * s), v(10.86, 0.36, 0.37), BLACK);
			q.block(v(0., 5.64, 3.4 * s), v(6.92, 0.1, 0.21), LIGHT);
			q.block(v(-2., 0.026, s * 1.18), v(7.26, 0.052, 0.11), BRONZE);
			if linked(plan, id.tower, s) {
				q.block(v(0., 3.93, 6.25 * s), v(3.63, 0.22, 0.26), BRONZE);
			}
		}
	});
	q.group(Detail::Workroom, |q| {
		for s in [-1., 1.] {
			q.block(v(-2.99, 0.48, s * 3.83), v(2.86, 0.96, 1.72), wood(0x73472d));
			q.block(v(-2.99, 1., s * 3.83), v(3.05, 0.12, 1.83), paint);
			for j in 0..3 {
				let p = v(-3.86 + j as f32 * 0.86, 1.06, s * 3.83);
				q.cone(p + Vec3::Y * 0.33, 0.34, 0.27, 0.66, BLACK);
				q.cylinder(p + Vec3::Y * 0.66, 0.32, 0.09, BRONZE);
			}
		}
		q.batter(v(3.39, 0.36, 0.), v(3.45, 0.72, 8.34), 0.93, INK);
		match kind {
			0 => {
				for j in -2..=2 {
					let z = j as f32 * 1.38;
					let hub = v(3.32, 2.27, z);
					q.instance(
						Form::Frustum(1000),
						hub,
						v(0.47, 0.52, 0.47),
						Quat::from_rotation_x(FRAC_PI_2),
						RUST,
					);
					for i in 0..3 {
						let a = i as f32 * TAU / 3. + j as f32 * 0.38;
						q.beam(hub, hub + v(a.sin(), a.cos(), 0.) * 1.47, 0.14, BRONZE);
					}
					q.torus(v(3.32, 2.27, z), 1.52, 0.19, Quat::from_rotation_x(FRAC_PI_2), BRONZE);
					q.torus(v(3.32, 2.27, z), 1.27, 0.08, Quat::from_rotation_x(FRAC_PI_2), JADE);
				}
				for s in [-1., 1.] {
					q.batter(v(3.32, 1.51, 3.66 * s), v(1.94, 1.61, 0.41), 0.51, BLACK);
					q.torus(
						v(3.32, 2.27, 3.66 * s),
						0.48,
						0.12,
						Quat::from_rotation_x(FRAC_PI_2),
						BRONZE,
					);
				}
				q.beam(v(3.32, 2.27, -3.95), v(3.32, 2.27, 3.95), 0.59, BLACK);
			}
			1 => {
				for s in [-1., 1.] {
					q.cylinder(v(2.19, 3.1, 3.8 * s), 0.1, 5.35, BRONZE);
				}
				for j in 0..3 {
					let a = v(2.18, 5.61 - j as f32 * 1.12, -3.8);
					q.arc_sail(
						a,
						a + Vec3::Z * 7.6,
						1.,
						1.73,
						[LINEN, Finish::Sailcloth.tint(0x99432b), LINEN][j],
					);
				}
				for j in -3..=3 {
					q.instance(
						Form::Frustum(1000),
						v(3.36, 1.17, j as f32),
						v(0.44, 2.55, 0.44),
						Quat::from_rotation_z(FRAC_PI_2),
						cloth(0x99432b),
					);
				}
			}
			2 => {
				q.block(v(2.93, 0.83, 0.), v(2.8, 0.22, 7.9), wood(0x79482f));
				for j in -1..=1 {
					let z = j as f32 * 2.4;
					q.section(v(2.65, 0., z), FRAC_PI_2, furniture::scrolls);
					q.block(v(4.13, 1.91, z), v(0.19, 1.93, 2.13), JADE);
					for i in 0..5 {
						q.block(v(4., 1.32 + 0.29 * i as f32, z), v(0.12, 0.045, 1.54), BRONZE);
					}
				}
			}
			_ => {
				for j in -1..=1 {
					let z = j as f32 * 2.62;
					q.cone(v(3.26, 2.45, z), 1.23, 0.89, 3.46, JADE);
					for y in [1.17, 3.71] {
						q.torus(
							v(3.26, y, z),
							if y < 2. { 1.18 } else { 0.94 },
							0.097,
							Quat::IDENTITY,
							BRONZE,
						);
					}
					q.cone(v(3.26, 4.58, z), 0.89, 0.35, 0.8, BLACK);
				}
			}
		}
	});
}
