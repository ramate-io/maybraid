//! Low striped canopy and an open well. Each counter faces the gallery.
//! Keep the awnings and counter displays visible from the opposite side.
use super::*;

const IRON: u32 = alloy(0x28443d);
const RUST: u32 = brass(0xab6a31);
const BAY: f32 = TAU / 20.;
pub(super) const STALL: f32 = 16.43;

fn booth(
	q: &mut Quarter,
	plan: RingPlan,
	id: RingRoom,
	build: fn(&mut Quarter, SeededHash, usize),
) {
	let i = u32::from(id.bay());
	let level = u32::from(id.level());
	let h = SeededHash::new(plan.seed().wrapping_add(i * 407 + level * 811));
	q.section(Vec3::Z * STALL, PI, |q| build(q, h, (i + level) as usize));
}

pub(super) fn goods(q: &mut Quarter, plan: RingPlan, id: RingRoom) {
	q.section(Vec3::Y * id.floor(), id.bay() as f32 * BAY, |q| {
		q.group(Detail::Hall, |q| booth(q, plan, id, bazaar::booth_shelves));
	});
}

pub(super) fn build(q: &mut Quarter, plan: RingPlan) {
	let h = SeededHash::new(plan.seed());
	q.block(v(0., -2.5, 0.), v(57., 5., 65.), flagstone(0xc69972));
	q.cylinder(v(0., -0.1, 0.), 21., 0.24, marble(0xe4ceaa));
	for side in [-1., 1.] {
		for i in [-2, -1, 1, 2] {
			let p = v(24. * side, 0., i as f32 * 10.);
			q.batter(p, v(4., 1., 4.), 0.94, ashlar(0xca9b61));
			q.trees.push(p + Vec3::Y * 0.5);
		}
	}
	for level in 0..3 {
		let y = H * level as f32;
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
					let rise = (j + 1) as f32 * H / 25.;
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
				q.cylinder(post, 0.16, H, IRON);
				q.cone(post + Vec3::Y * 1.88, 0.16, 0.58, 0.72, RUST);
				// Carry the upper posts over the four radial entrances.
				if i % 5 == 0 && level == 0 {
					for x in [-2.42, 2.42] {
						q.cylinder(v(x, 2.25, 19.1), 0.2, H, IRON);
					}
					q.block(v(0., 3.87, 19.1), v(5.26, 0.51, 0.53), IRON);
				} else {
					q.cylinder(v(0., 2.25, 19.1), 0.24, H, IRON);
				}
				if i % 5 != 0 {
					booth(q, plan, RingRoom(level * 20 + i), bazaar::booth_front);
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
				// Keep the lower braces below the next gallery.
				let rise = if level == 2 { 1.2 } else { 0.48 };
				q.beam(a, a + v(0., rise, -7.98), 0.17, IRON);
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

	q.view("ring-stair", v(8.39, 1.62, 6.), v(8.39, 5., -4.), 1.34);
	q.view("ring-upper", v(0., 2. * H + 1.62, 12.), v(0., 2. * H + 2., -12.), 1.34);
	q.view("ring-stalls", ray(36., 12.3, H + 1.62), ray(36., 16.4, H + 1.49), 1.37);
}
