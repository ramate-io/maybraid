//! Iron Hall. Repeating iron bays, open cross aisles and two low sheds
//! flank a lantern roof. Goods arrive through the back of each stall.
use super::*;
use bevy_math::vec3 as v;
const IRON: u32 = alloy(0x28443d);
const COPPER: u32 = alloy(0x587968);
const RUST: u32 = brass(0xab6a31);
const BONE: u32 = 0xe0c8a3;

mod crossing;
pub(super) fn build(q: &mut Quarter, seed: u32) {
	let plan = crossing::Plan::new(seed);
	let bays = plan.bays;
	let len = bays as f32 * 5.;
	q.public_walk = Some([v(-1.4, 0., len * 0.46), v(-1.4, 0., -len * 0.46)]);
	q.block(v(0., -2.53, 0.), v(61., 5., 74.), flagstone(0x98745b));
	q.block(v(0., -0.26, 0.), v(40., 0.52, len + 2.), flagstone(0xd5b585));
	for side in [-1., 1.] {
		for x in [3.26, 9.1, 16.9] {
			q.block(v(x * side, 0.02, 0.), v(0.33, 0.04, len), tile(0x304f4a));
		}
		for j in 0..7 {
			let z = (j as f32 - 3.) * 9.;
			if side == plan.side && (z - plan.z()).abs() < 10. {
				continue;
			}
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
				if bay == plan.cross || (bay == plan.freight && s == plan.side) {
					continue;
				}
				for (row, x) in [5.9, 14.44].into_iter().enumerate() {
					// Clear the two diagonal approaches up to the bridge.
					if row == 0 && (1..=2).contains(&((bay as i32 - plan.cross as i32) * s as i32))
					{
						continue;
					}
					let id = bay as usize * 4 + row * 2 + usize::from(s > 0.);
					q.section(v(x * s, 0., 2.5), -s * FRAC_PI_2, |q| {
						let h = SeededHash::new(seed.wrapping_add(id as u32 * 521));
						bazaar::booth_front(q, h, id);
						q.group(Detail::Fittings, |q| bazaar::booth_shelves(q, h, id));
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
	plan.build(q);
	q.view("iron-hall", v(29., 22., 52.), v(0., 6., 2.), 0.93);
	q.view("iron-nave", v(1.14, 1.68, 21.), v(0., 5.62, 3.), 1.19);
	q.view("iron-fanlight", v(2., 2., 36.), v(0., 7., 18.), 1.18);
	q.view("iron-sheds", v(-10.68, 1.7, plan.z() - 6.), v(-8., 2.9, plan.z() + 2.), 1.15);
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

// Retain the original still-camera names for callers of the pre-split API.
impl Quarter {
	pub fn iron_hall(seed: u32) -> Self {
		let mut hall = Self::generate(QuarterKind::IronHall, seed);
		for view in &mut hall.views {
			view.name = view.name.strip_prefix("iron-").unwrap_or(view.name);
		}
		hall
	}
}
