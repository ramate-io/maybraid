//! The podium is built around two stair wells and a third, optional,
//! cut for the assembly floor. All coordinates are relative to the nave.
use super::*;
pub(super) const FLOOR: f32 = -5.04;
const END: f32 = 13.08;

pub(super) fn rail(q: &mut Quarter, a: Vec3, b: Vec3) {
	let posts = (a.distance(b) / 2.).ceil() as usize;
	for i in 0..=posts {
		let p = a.lerp(b, i as f32 / posts as f32);
		q.beam(p, p + Vec3::Y, 0.1, INK);
	}
	q.beam(a + Vec3::Y, b + Vec3::Y, 0.14, GOLD);
	q.beam(a + Vec3::Y * 0.2, b + Vec3::Y * 0.2, 0.19, INK);
}

fn deck(q: &mut Quarter, x: f32, w: f32, start: f32, end: f32) {
	q.block(v(x, -0.16, (start + end) * 0.5), v(w, 0.32, end - start), flagstone(0xc4aa8c));
}

pub(super) fn build(q: &mut Quarter, plan: Plan) {
	let base = basalt(0x66595a);
	q.block(v(0., FLOOR - 3.79, -3.), v(80., 7.36, 58.), base);
	q.block(v(0., FLOOR - 0.06, -3.), v(80., 0.12, 58.), flagstone(0xab9074));
	q.block(v(0., -2.65, -21.), v(80., 4.78, 22.), base);
	for s in [-1., 1.] {
		q.block(v(22.75 * s, -2.65, -4.), v(34.5, 4.78, 12.), base);
	}
	q.block(v(0., -3.61, -4.), v(11., 2.86, 12.), base);
	deck(q, 0., 80., -32., -10.);
	for side in [-1., 1.] {
		deck(q, side * 22.75, 34.5, -10., 0.);
	}
	if plan.hall != EclipseHall::Assembly {
		deck(q, 0., 11., -10., 0.);
	}
	deck(q, 0., 80., 0., 3.);
	deck(q, 0., 37., 3., END);
	deck(q, 0., 80., END, 26.);
	for s in [-1., 1.] {
		deck(q, 30.75 * s, 18.5, 3., END);
		q.block(v(31.5 * s, -2.65, 14.), v(17., 4.78, 24.), base);
		q.block(v(14.2 * s, -2.65, 25.57), v(17.6, 4.78, 0.83), base);
		for i in 0..28 {
			q.block(
				v(20. * s, -0.18 * (i + 1) as f32 - 0.16, 3.18 + 0.36 * i as f32),
				v(3., 0.32, 0.36),
				if i % 4 == 0 { WHITE } else { CHALK },
			);
		}
		for x in [18.5, 21.5] {
			rail(q, v(x * s, 0., 3.), v(x * s, 0., END));
			q.block(v(x * s, -2.65, 7.53), v(0.22, 4.78, 11.02), INK);
			q.beam(v(x * s, 0.95, 3.), v(x * s, FLOOR + 0.95, END), 0.13, GOLD);
		}
		rail(q, v(18.5 * s, 0., END), v(21.5 * s, 0., END));
		// Colonnades divide the water aisle from the store bays.
		for x in [7., 17.] {
			for z in [7., 13., 21., 24.5] {
				q.batter(v(s * x, -2.65, z), v(0.89, 4.8, 0.89), 0.68, INK);
				q.block(v(s * x, -0.82, z), v(1.27, 0.36, 1.27), COPPER);
			}
			q.block(v(s * x, -0.55, 14.), v(1.34, 0.56, 24.), CHALK);
		}
		for i in 0..7 {
			let z = 4. + 3.4 * i as f32;
			q.block(v(5.5 * s, -0.56, z), v(0.095, 0.21, 2.51), LIGHT);
		}
		q.block(v(s * 12., FLOOR + 0.38, 10.), v(8., 0.76, 2.36), INK);
		q.block(v(s * 12., FLOOR + 0.77, 10.), v(7.63, 0.04, 2.), Finish::Pool.tint(0x144a51));
	}
	q.section(v(0., FLOOR, 11.), 0., |q| {
		q.block(v(0., 0.16, 0.), v(7.84, 0.32, 12.), WHITE);
		q.block(v(0., 0.33, 0.), v(7.46, 0.05, 11.56), Finish::Pool.tint(0x116366));
		for i in -3i32..=3 {
			let x = i as f32 * 0.83;
			q.cylinder(v(x, 2.66, -3.), 0.21, 4.41 - 0.54 * i.abs() as f32, COPPER);
			q.cylinder(v(x, 1.02, -3.), 0.063, 1.25, BLUE);
		}
	});
	q.light(v(0., -2.32, 11.), 0x8fe6e5, 24000., 19.);
	q.light(v(13., -2.4, 19.), 0xffca7c, 25000., 16.);
	// A second approach runs underneath the upper bridge. The sloping
	// arch haunches stay outside the central path.
	q.block(v(0., FLOOR - 0.45, 41.), v(8., 0.9, 30.), flagstone(0x968877));
	for s in [-1., 1.] {
		q.block(v(3.93 * s, FLOOR + 0.38, 39.), v(0.21, 0.76, 26.), INK);
		q.block(v(3.93 * s, FLOOR + 0.79, 39.), v(0.23, 0.07, 26.), COPPER);
	}
	q.block(v(0., FLOOR - 0.45, 54.), v(19., 0.9, 4.), CHALK);
	for s in [-1., 1.] {
		// Side approaches climb to the first landing of the high bridge.
		for i in 0..28 {
			q.block(
				v(8.54 * s, FLOOR + 0.18 * (i + 1) as f32 - 0.21, 56.18 + 0.36 * i as f32),
				v(2.08, 0.42, 0.36),
				CHALK,
			);
		}
		q.block(v(8.54 * s, -0.48, 67.04), v(2.08, 0.96, 1.92), INK);
		rail(q, v(9.6 * s, FLOOR, 56.), v(9.6 * s, 0., 66.08));
	}
	q.view("eclipse-water", v(0., FLOOR + 1.62, 23.), v(0., -2.9, 8.), 1.32);
	q.view("eclipse-store", v(19.5, FLOOR + 1.62, 14.5), v(13., -3.4, 18.), 1.29);
	q.view("eclipse-low", v(1.2, FLOOR + 1.62, 45.), v(0., -2.67, 15.), 1.26);
}
pub(super) fn stores(q: &mut Quarter, ceramics: bool) {
	for i in -2..=2 {
		let x = i as f32 * 1.14;
		if ceramics {
			q.cone(v(x, 0.49, 0.), 0.31, 0.54, 0.98, glaze(0x235564));
			q.cone(v(x, 1.18, 0.), 0.54, 0.23, 0.4, JADE);
			q.cylinder(v(x, 1.4, 0.), 0.29, 0.11, GOLD);
		} else {
			for j in 0..(if i % 2 == 0 { 2 } else { 1 }) {
				let p = v(x, 0.49 + j as f32, 0.);
				q.block(p, v(1., 0.95, 1.35), wood(0x874634));
				for dx in [-0.34, 0.34] {
					q.block(p + Vec3::X * dx, v(0.08, 1., 1.39), COPPER);
				}
			}
		}
	}
	q.section(v(0., 0., 4.), 0., |q| {
		furniture::table(q);
		furniture::scrolls(q)
	});
}
