//! A single turn between landings. The 66 degree opening by the
//! balcony serves both flights on a stacked floor.
use super::*;
const START: f32 = 33. * PI / 180.;
const STEP: f32 = 14. * PI / 180.;
pub(super) const COUNT: usize = 22;
pub(super) fn well(p: Pod) -> f32 {
	(285. / p.r).round() * p.r / 100.
}
pub(super) fn tread(j: usize) -> (f32, f32) {
	(START + STEP * (j as f32 - 0.5), -RISE * j as f32 / COUNT as f32)
}
pub(super) fn build(q: &mut Quarter, p: Pod) {
	let hole = well(p);
	for floor in 0..=p.levels {
		q.section(Vec3::NEG_Y * (floor as f32 * RISE), 0., |q| {
			let material = if floor == 0 { flagstone(0xbca682) } else { WOOD };
			for yaw in [0., PI] {
				arc(q, -0.115, p.r, 0.23, yaw, 180, (285. / p.r).round() as u8, material);
				arc(q, -0.234, p.r + 0.025, 0.115, yaw, 180, 96, INK);
				arc(q, 0.012, p.r - 0.32, 0.02, yaw, 180, 99, AMBER);
			}
			arc(q, -0.107, hole + 0.012, 0.215, 0., 66, 34, WOOD);
			q.cylinder(Vec3::Y * 1.99, 1.04, 4.02, INK);
			q.cylinder(Vec3::Y * 0.31, 1.14, 0.61, JADE);
			for y in [0.64, 3.16] {
				q.cylinder(Vec3::Y * y, 1.08, 0.072, AMBER);
			}
			if floor == p.levels {
				arc(q, -0.107, hole + 0.012, 0.215, PI, 294, 34, WOOD);
				return;
			}
			// At the bottom one can step directly into the room. A solid
			// raised lip on the deck keeps the opening legible at distance.
			arc(q, 0.126, hole + 0.13, 0.252, PI, 294, 95, JADE);
			q.group(Detail::Facade, |q| {
				arc(q, 1., hole + 0.12, 0.098, PI, 294, 96, AMBER);
				for i in 0..=14 {
					let d = ray(START + i as f32 * STEP * 1.5);
					q.block(d * (hole + 0.06) + Vec3::Y * 0.57, v(0.095, 0.86, 0.095), INK);
				}
			});
			for j in 1..COUNT {
				let (a, y) = tread(j);
				arc(
					q,
					y - 0.114,
					hole + 0.006,
					0.228,
					a,
					14,
					35,
					if j % 3 == 0 { WOOD } else { basalt(0x917367) },
				);
				let tip = ray(a) * (hole - 0.19) + Vec3::Y * y;
				if j % 4 == 1 {
					q.cylinder(tip, 0.067, 0.018, PEARL);
				}
			}
			// A continuous rail descends along the shaft.
			q.group(Detail::Facade, |q| {
				for i in 0..=COUNT {
					let pos = |k: usize| {
						let (a, y) = tread(k);
						ray(a) * 1.23 + Vec3::Y * (y + 0.89)
					};
					if i > 0 {
						q.beam(pos(i - 1), pos(i), 0.09, AMBER);
					}
					if i % 4 == 0 {
						q.beam(pos(i), pos(i) - ray(tread(i).0) * 0.25, 0.08, INK);
					}
				}
			});
		});
	}
}
