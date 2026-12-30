//! The city of Orra stores a season of rain in the hill. The keepers
//! own the high court, the clockmakers mend the lifting gear and newer
//! canal houses project above the traffic. The two races never cross
//! the walk without a capstone.
use super::*;
use bevy_math::vec3 as v;
use houses::{Style, STYLES};

const GOLD: u32 = brass(0xc68a43);
const INK: u32 = alloy(0x32464b);
const LIME: u32 = 0xf0d6a7;
const CLAY: u32 = 0xb15f37;
const DYES: [u32; 5] = [0xb63f28, 0xe4a335, 0x176a74, 0xe1c18a, 0x333d66];

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let h = SeededHash::new(seed);
	q.view("orra", v(-46., 37., -64.), v(0., 9., 6.), 0.98);
	q.view("races", v(-1.45, 1.82, -29.), v(0., 13., 25.), 0.97);
	q.view("veins", v(3.4, 5., 14.), v(4., 10.7, 20.5), 1.04);
	q.view("steps", v(2.15, 1.72, -3.6), v(-3., 13., 29.), 1.26);
	q.view("kilns", v(49., 20., -27.), v(-3., 12., 14.), 1.01);
	q.view("gutter", v(-26., 1.81, -33.), v(-26., 4.15, 0.), 1.2);
	q.view("court", v(-6., 12., -28.), v(1., 12., 21.), 1.03);
	// A sliver of the old red brick road survives between two later
	// glazed channels. The paving projects just above the fieldstone.
	q.block(v(0., -2.51, 0.), v(96., 5., 94.), flagstone(0xb69878));
	q.block(v(0., 0., -16.), v(6.55, 0.055, 60.), tile(0xc77f58));
	q.block(v(0., 1.17, 31.), v(47., 2.36, 31.), flagstone(0x9d6c51));
	for i in 0..14 {
		let y = (i + 1) as f32 * 2.35 / 14.;
		q.block(v(0., y * 0.5, 10.44 + i as f32 * 0.38), v(19.4, y, 0.39), flagstone(0xe3bb85));
	}
	q.section(v(0., 2.35, 29.), 0., |q| cistern::build(q, seed));
	q.batter(v(0., 6.2, 43.), v(2.55, 12.4, 3.7), 0.7, 0xb58460);
	for (bank, sign) in [-1., 1.].into_iter().enumerate() {
		race(q, sign);
		for row in 0..4 {
			let id = (bank * 4 + row) as u32;
			let x = [11., 20., 32., 42.][row];
			// The runoff side of the back-to-back houses faces a narrow
			// service alley. Wide transverse openings subdivide each run.
			let face = if row % 2 == 0 { sign } else { -sign };
			let count = if row < 2 { 7 } else { 10 };
			for lot in 0..count {
				let key = SeededHash::new(seed.wrapping_add(641 * (1 + id * 31 + lot)));
				let w = 5.73 + key.unit(8) * 0.96;
				let d = 5.4 + key.unit(4) * 1.23;
				let z = -39.
					+ lot as f32 * 7.5
					+ if lot >= 4 { 3. } else { 0. }
					+ if lot >= 7 { 3. } else { 0. };
				let at = v(sign * (x + 0.75 * (key.unit(13) - 0.5)), 0., z);
				let style = if key.unit(27) < 0.38 {
					STYLES[(key.unit(28) * 2.999) as usize]
				} else if z > 3. {
					Style::Rain
				} else if sign < 0. {
					Style::Clock
				} else {
					Style::Canal
				};
				let trade = (lot + id + seed % 4) % 4;
				q.section(at, face * FRAC_PI_2 + (key.unit(14) - 0.5) * 0.08, |q| {
					houses::build(q, key, w, d, trade, style);
					if row <= 2 {
						shop::fit(q, key, w, d, trade);
					} else {
						for n in -3..=3 {
							q.block(
								v(n as f32 * 0.38, 1.23, -d * 0.5),
								v(0.36, 2.4, 0.1),
								wood(0x77452d),
							);
						}
					}
				});
				if row == 1 && lot % 2 == 0 {
					let k = key.unit(56);
					// Bolt canvas between opposing houses above the side lane.
					q.section(v(sign * 26., 0., z), sign * FRAC_PI_2, |q| {
						for j in 0..3 {
							let x = (j as f32 - 1.) * 1.64;
							let a = v(x, 3.31 + k, -3.38);
							let b = v(x, 4.1 + k * 0.8, 3.38);
							q.arc_sail(a, b, 1.68, 0.58, cloth(DYES[(j + lot) as usize % 5]));
							q.beam(a, b, 0.035, wood(0x583428));
						}
					});
				}
			}
		}
		for i in 0..6 {
			let z = -36. + i as f32 * 8.45;
			let foot = v(sign * 5.2, 0., z);
			if i == 0 {
				q.cone(foot + Vec3::Y * 0.3, 0.84, 1., 0.6, flagstone(0xd0ab7b));
				q.trees.push(foot + Vec3::Y * 0.58);
			} else {
				standard(q, foot, DYES[(i + bank * 2) % 5], h.unit(50 + (bank * 13 + i) as u32));
			}
		}
		for i in 0..3 {
			let p = v(16. * sign, 0., 11. + i as f32 * 1.8);
			q.batter(p + Vec3::Y * 1.18, v(13., 2.54, 2.), 0.92, CLAY);
			q.block(p + Vec3::Y * 2.52, v(12.1, 0.16, 1.85), tile(0xc47e4e));
		}
		for x in [12., 20.] {
			q.trees.push(v(sign * x, 2.61, 12.2));
		}
		for z in [-42., -12., 16., 40.] {
			q.trees.push(v(sign * 46.2, 0., z));
		}
		q.section(v(sign * 26., 0., -11.25), 0., |q| lift(q, sign));
		for j in 0..5 {
			q.section(v(sign * (4.5 + 9. * j as f32), 0., 43.), 0., |q| aqueduct(q, sign));
		}
	}
}

fn race(q: &mut Quarter, sign: f32) {
	let x = sign * 3.89;
	q.block(v(x, 0.05, -18.), v(1.2, 0.14, 56.), glaze(0x28828b));
	for hand in [-1., 1.] {
		q.block(v(x + 0.59 * hand, 0.085, -18.), v(0.11, 0.22, 56.), flagstone(0xf3d297));
	}
	for n in 0..8 {
		let z = -42. + n as f32 * 7.25;
		q.block(v(x, 0.20, z), v(1.49, 0.14, 2.23), flagstone(0xdba76b));
		for side in [-1., 1.] {
			q.block(v(x, 0.275, z + side), v(1.45, 0.024, 0.08), GOLD);
		}
	}
}

fn standard(q: &mut Quarter, p: Vec3, dye: u32, k: f32) {
	let high = 4.8 + 1.7 * k;
	q.batter(p + Vec3::Y * 0.44, v(0.72, 0.91, 0.72), 0.7, flagstone(0xb45f3b));
	q.cylinder(p + Vec3::Y * high * 0.5, 0.064, high, INK);
	q.ball(p + Vec3::Y * high, Vec3::splat(0.17), GOLD);
	q.beam(p + v(-0.94, high - 0.36, 0.), p + v(0.94, high - 0.36, 0.), 0.084, wood(0x5a3931));
	for j in 0..3 {
		let x = (j as f32 - 1.) * 0.54;
		let len = 2.09 - 0.55 * x.abs();
		q.rot(
			p + v(x, high - 0.36 - len * 0.5, 0.15),
			v(0.516, len, 0.038),
			Quat::from_rotation_x(-0.154),
			cloth(dye),
		);
		q.ball(p + v(x, high - 0.34 - len, 0.31), Vec3::splat(0.081), GOLD);
	}
}

// Sluice gates carry the same fork mark as the reservoir.
fn lift(q: &mut Quarter, hand: f32) {
	for side in [-1., 1.] {
		q.batter(v(side * 2.5, 5., 0.), v(1.16, 10., 2.6), 0.66, CLAY);
	}
	q.block(v(0., 6.6, 0.), v(6., 1.42, 2.6), wood(0x6a4230));
	q.vault(v(0., 7.31, 0.), v(5.8, 1.97, 2.7), alloy(0x387474));
	for side in [-1., 1.] {
		let p = v(0., 8., side * 1.56);
		for j in -2..=2 {
			let x = j as f32 * 0.75;
			let head = p + v(x, 0.22 + x.abs() * 0.55, 0.);
			q.beam(head, p + v(x * 0.65, -1.43 + x.abs() * 0.28, 0.), 0.21, GOLD);
			q.beam(head, p + v(x, 0., -side * 0.65), 0.14, INK);
			q.cone(head - v(0.35 * x, 2.05, 0.), 0.058, 0.23, 0.93, INK);
		}
	}
	q.light(v(hand, 5.2, -0.79), 0xffac57, 1700., 6.);
}

fn aqueduct(q: &mut Quarter, hand: f32) {
	q.batter(v(hand * 4.5, 6.2, 0.), v(2.55, 12.4, 3.7), 0.7, 0xb58460);
	for i in 0..15 {
		let a = PI * (i as f32 + 0.5) / 15.;
		q.rot(
			v(a.cos() * 3.9, 8. + 3.9 * a.sin(), 0.),
			v(1.18, 1.28, 2.51),
			Quat::from_rotation_z(a),
			flagstone(if i % 2 == 0 { 0xdbab7a } else { 0xc78f61 }),
		);
	}
	q.block(v(0., 12.41, 0.), v(9., 1.4, 2.46), LIME);
	q.block(v(0., 13.21, 0.), v(9., 0.27, 2.77), tile(0x874023));
}
