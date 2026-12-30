//! The Spindle. Repeating iron bays, open cross aisles and two low sheds
//! flank a lantern roof. Goods arrive through the back of each stall.
use super::*;
use bevy_math::vec3 as v;
const IRON: u32 = alloy(0x28443d);
const COPPER: u32 = alloy(0x587968);
const RUST: u32 = brass(0xab6a31);
const BONE: u32 = 0xe0c8a3;

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let bays = 7 + 2 * (seed % 2);
	let len = bays as f32 * 5.;
	q.block(v(0., -2.53, 0.), v(61., 5., 74.), flagstone(0x98745b));
	q.block(v(0., -0.26, 0.), v(40., 0.52, len + 2.), flagstone(0xd5b585));
	for side in [-1., 1.] {
		for x in [3.26, 9.1, 16.9] {
			q.block(v(x * side, 0.02, 0.), v(0.33, 0.04, len), tile(0x304f4a));
		}
		for j in 0..7 {
			let z = (j as f32 - 3.) * 9.;
			let p = v(side * 24., 0., z);
			q.batter(p, v(3., 0.97, 4.88), 0.92, flagstone(0x907054));
			q.trees.push(p + Vec3::Y * 0.44);
		}
	}
	for bay in 0..=bays {
		let z = 5. * bay as f32 - len * 0.5;
		q.section(v(0., 0., z), 0., |q| {
			truss(q, bay == 0 || bay == bays);
			if bay == bays {
				return;
			}
			// Each side has a continuous loading aisle behind the booths.
			for s in [-1., 1.] {
				q.rot(
					v(13.29 * s, 7.1, 2.5),
					v(11.86, 0.23, 5.04),
					Quat::from_rotation_z(-0.25 * s),
					COPPER,
				);
				q.rot(
					v(1.84 * s, 15.66, 2.5),
					v(4.12, 0.23, 5.05),
					Quat::from_rotation_z(-0.39 * s),
					IRON,
				);
				q.block(v(s * 3.58, 13.48, 2.5), v(0.175, 0.26, 5.1), RUST);
				// Gaps at the ridge let daylight in between the ribs.
				q.arc(
					v(0., 6., 2.5),
					v(8.58, 8.58, 5.01),
					Quat::from_rotation_z(s * 0.99),
					61,
					98,
					COPPER,
				);
				for k in 0..5 {
					q.cylinder(v(s * 3.6, 14.11, k as f32 + 0.5), 0.043, 1.76, IRON);
				}
				if bay == bays / 2 {
					continue;
				}
				for (row, x) in [5.9, 14.44].into_iter().enumerate() {
					let id = bay as usize * 4 + row * 2 + usize::from(s > 0.);
					q.section(v(x * s, 0., 2.5), -s * FRAC_PI_2, |q| {
						bazaar::booth(q, SeededHash::new(seed.wrapping_add(id as u32 * 521)), id)
					});
				}
			}
			if bay % 2 == 0 {
				q.light(v(0., 5.3, 2.5), 0xffbd72, 3400., 9.);
			}
		});
	}
	for s in [-1., 1.] {
		q.section(v(0., 0., s * len * 0.5), if s < 0. { PI } else { 0. }, |q| {
			// Woven fanlight. Leave a clear entrance for carts below it.
			for j in -15..=15 {
				let x = j as f32 * 0.48;
				let high = (7.72f32.powi(2) - x * x).sqrt();
				q.beam(v(x, 6.2, 0.13), v(x, 6. + high, 0.13), 0.092, IRON);
				q.rot(
					v(x, 6.1 + high * 0.37, 0.18),
					v(0.45, 0.45, 0.09),
					Quat::from_rotation_z(PI / 4.),
					if j % 3 == 0 { RUST } else { tile(0x217579) },
				);
			}
			for side in [-1., 1.] {
				for j in 0..4 {
					let x = side * (9.71 + j as f32 * 2.57);
					let p = v(x, 0., 0.);
					q.batter(p + Vec3::Y * 2.59, v(0.66, 5.19, 1.2), 0.7, flagstone(0x956440));
					if j < 3 {
						q.arc(
							p + v(side * 1.285, 4.25, 0.),
							v(1.44, 1.26, 0.81),
							Quat::IDENTITY,
							180,
							76,
							BONE,
						);
					}
				}
				q.arc_sail(
					v(5.87 * side, 6., 0.),
					v(5.87 * side, 3.85, 5.),
					3.69,
					0.27,
					cloth(0x984026),
				);
				q.cylinder(v(side * 5.87, 1.95, 5.), 0.103, 3.91, IRON);
				q.beam(v(side * 4., 3.84, 5.), v(side * 7.75, 3.84, 5.), 0.115, IRON);
			}
		});
	}
	q.view("hall", v(29., 22., 52.), v(0., 6., 2.), 0.93);
	q.view("nave", v(1.14, 1.68, 21.), v(0., 5.62, 3.), 1.19);
	q.view("fanlight", v(2., 2., 36.), v(0., 7., 18.), 1.18);
	q.view("sheds", v(-9.71, 1.7, -6.), v(-7.6, 2.9, 2.), 1.15);
}
fn truss(q: &mut Quarter, end: bool) {
	let hub = v(0., 6., 0.);
	q.arc(hub, v(8.6, 8.6, 0.47), Quat::IDENTITY, 180, 95, IRON);
	q.arc(hub, v(7.82, 7.82, 0.33), Quat::IDENTITY, 180, 97, RUST);
	for j in 0..44 {
		let joint = |i: i32| {
			let t = PI * i as f32 / 44.;
			hub + v(t.cos(), t.sin(), 0.) * if i % 2 == 0 { 7.68 } else { 8.45 }
		};
		q.beam(joint(j), joint(j + 1), 0.113, IRON);
	}
	for s in [-1., 1.] {
		for (x, y) in [(8., 6.2), (18., 5.87)] {
			let foot = Vec3::X * s * x;
			q.cylinder(foot + Vec3::Y * y * 0.5, 0.225, y, IRON);
			q.batter(foot + Vec3::Y * 0.64, v(0.98, 1.36, 1.05), 0.72, flagstone(0x925441));
			q.cone(foot + Vec3::Y * (y - 0.43), 0.23, 0.69, 0.95, RUST);
			for hand in [-1., 1.] {
				q.beam(foot + Vec3::Y * 3.86, foot + v(0., y - 0.13, 1.92 * hand), 0.13, IRON);
			}
		}
		q.beam(v(s * 8., 8.34, 0.), v(s * 19., 5.65, 0.), 0.38, IRON);
		q.beam(v(s * 3.68, 14., 0.), v(0., 16.56, 0.), 0.29, RUST);
		q.beam(v(s * 3.68, 13., 0.), v(s * 3.68, 15., 0.), 0.24, IRON);
		if !end {
			let lamp = v(s * 2.9, 4.76, 0.);
			q.beam(lamp, lamp + Vec3::Y * 3.64, 0.039, RUST);
			q.cone(lamp, 0.26, 0.38, 0.74, glow(0xf5b262));
			q.cone(lamp + Vec3::Y * 0.51, 0.54, 0.13, 0.34, IRON);
		}
	}
	let y = if end { 6.2 } else { 8.4 };
	q.block(v(0., y, 0.), v(16.7, 0.22, 0.3), IRON);
}

// A second plan for the hall. Two stairs inside the atrium leave a
// continuous gallery between each landing and the stall fronts.
pub(super) fn galleries(q: &mut Quarter, seed: u32) {
	const STOREY: f32 = 4.5;
	const BAY: f32 = TAU / 20.;
	let h = SeededHash::new(seed);
	q.block(v(0., -2.5, 0.), v(57., 5., 65.), flagstone(0xc69972));
	q.cylinder(v(0., -0.1, 0.), 21., 0.24, marble(0xe4ceaa));
	for side in [-1., 1.] {
		for i in -2..=2 {
			let p = v(24. * side, 0., i as f32 * 10.);
			q.batter(p, v(4., 1., 4.), 0.94, ashlar(0xca9b61));
			q.trees.push(p + Vec3::Y * 0.5);
		}
	}
	for level in 0..3 {
		let y = STOREY * level as f32;
		for hand in [-1., 1.] {
			let turn = Quat::from_rotation_x(hand * FRAC_PI_2);
			if level > 0 {
				q.arc(Vec3::Y * (y - 0.17), v(20., 20., 0.34), turn, 180, 50, ashlar(0xb2895e));
				q.arc(
					Vec3::Y * (y - 0.26),
					v(10.06, 10.06, 0.29),
					turn,
					180,
					97,
					tessera(0x146664),
				);
			}
			if level < 2 {
				for j in 0..25 {
					let rise = (j + 1) as f32 * STOREY / 25.;
					q.block(
						v(hand * 8.39, y + rise - 0.11, 4.32 - j as f32 * 0.36),
						v(2.08, 0.22, 0.37),
						wood(0x794a30),
					);
				}
				for s in [-1., 1.] {
					let x = hand * 8.39 + s * 0.94;
					q.beam(v(x, y, 4.52), v(x, y + 4.35, -4.47), 0.19, IRON);
					q.beam(v(x, y + 1.04, 4.52), v(x, y + 5.43, -4.47), 0.079, RUST);
					for j in 0..=8 {
						let p = v(x, y + 0.56 * j as f32, 4.36 - 1.09 * j as f32);
						q.cylinder(p + Vec3::Y * 0.48, 0.034, 1.04, IRON);
					}
				}
			}
			for end in [-1., 1.] {
				q.block(
					v(hand * 8.39, y - 0.15, end * 6.),
					v(2.14, 0.3, 3.06),
					flagstone(0xc08e5d),
				);
			}
		}
		for i in 0..20 {
			let angle = i as f32 * BAY;
			q.section(Vec3::Y * y, angle, |q| {
				let post = Quat::from_rotation_y(BAY * 0.5) * v(0., 2.25, 10.86);
				q.cylinder(post, 0.16, STOREY, IRON);
				q.cone(post + Vec3::Y * 1.88, 0.16, 0.58, 0.72, RUST);
				q.cylinder(v(0., 2.25, 19.1), 0.24, STOREY, IRON);
				if i % 5 != 0 {
					q.section(Vec3::Z * 16.43, PI, |q| {
						bazaar::booth(
							q,
							SeededHash::new(seed.wrapping_add(i * 407 + level * 811)),
							(i + level) as usize,
						)
					});
				}
				if level > 0 && !matches!(i, 3 | 7 | 13 | 17) {
					// Keep breaks at all four stair landings.
					q.arc(
						Vec3::Y * 0.54,
						v(10.24, 10.24, 1.08),
						Quat::from_rotation_x(FRAC_PI_2),
						18,
						98,
						IRON,
					);
				}
				let a = v(0., 3.64, 18.98);
				q.beam(a, a + v(0., 1.2, -7.98), 0.17, IRON);
				if level == 2 {
					let r = 3.3 + h.unit(42) * 0.77;
					q.beam(v(0., 4.36, 19.3), v(0., 6.72, 10.98), 0.32, IRON);
					q.beam(v(0., 6.72, 10.98), v(0., 10.8, r), 0.29, RUST);
					q.arc_sail(
						v(0., 6.82, 11.28),
						v(0., 4.61, 19.7),
						5.55,
						0.52,
						cloth(if i % 2 == 0 { 0x2e6762 } else { 0xb6693d }),
					);
					q.arc_sail(v(0., 10.91, r), v(0., 6.82, 11.24), 2.45, 0.61, cloth(0xe4c892));
					let bulb = v(0., 3.2, 9.88);
					q.beam(bulb, v(0., 6.8, 10.91), 0.037, RUST);
					q.cone(bulb, 0.23, 0.37, 0.93, glow(0xffca83));
				}
			});
		}
	}
	q.view("ring", v(24., 35., 39.), v(0., 7., 0.), 1.04);
	q.view("trading", v(2., 1.73, 9.4), v(0., 7.55, -8.), 1.28);
	q.view("landing", v(-8.12, 6.21, -5.78), v(5.5, 6.74, 1.8), 1.16);
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn paired_stairs_land_on_both_galleries() {
		let q = Quarter::generate(QuarterKind::Halles, 73);
		for sign in [-1., 1.] {
			let mut steps = q
				.parts
				.iter()
				.filter(|p| p.center.x * sign > 0. && p.scale == v(2.08, 0.22, 0.37))
				.collect::<Vec<_>>();
			steps.sort_by(|a, b| a.center.y.total_cmp(&b.center.y));
			assert_eq!(steps.len(), 50);
			for (i, p) in steps.iter().enumerate() {
				assert!((p.center.y + p.scale.y * 0.5 - (i + 1) as f32 * 0.18).abs() < 1e-4);
				if i % 25 == 24 {
					assert!(q.parts.iter().any(|a| a.form == Form::Block
						&& a.center.x == p.center.x
						&& a.center.z == -6.
						&& (a.center.y + a.scale.y * 0.5 - p.center.y - 0.11).abs() < 1e-4));
				}
			}
		}
	}
}
