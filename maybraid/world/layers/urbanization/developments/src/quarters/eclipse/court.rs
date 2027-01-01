use super::*;

pub(super) const STEPS: usize = 54;
pub(super) const RISE: f32 = ABOVE / STEPS as f32;
const TREAD: f32 = 14.53;
const WALK: f32 = 10.81;

pub(super) fn build(q: &mut Quarter, plan: Plan) {
	let stone = if plan.dark { basalt(0x625055) } else { CHALK };
	// The flights rise past the side doors. Three ground-level openings
	// break the heavy drum, with a continuous cornice tying it together.
	for side in [-1., 1.] {
		band(q, 49. * side, 62, 16.89, 86, 12.51, 12.51, stone);
		// The two rear gates open above the stair landings.
		band(q, 125. * side, 50, 16.89, 86, 12.51, 12.51, stone);
		band(q, 170. * side, 20, 16.89, 86, 12.51, 12.51, stone);
		band(q, 155. * side, 10, 16.89, 86, ABOVE, ABOVE, stone);
		band(q, 90. * side, 20, 16.89, 86, 12.51, 8.31, CHALK);
		band(q, 90. * side, 20, 16.93, 85, 4.41, 0.25, GOLD);
		for (y, h, r, mat) in [
			(10.46, 0.72, 17., INK),
			(10.63, 0.16, 17.13, GOLD),
			(11.84, 1.2, 17.46, WHITE),
			(12.11, 0.28, 17.62, COPPER),
			(12.53, 0.43, 17.19, INK),
		] {
			band(q, 75. * side, 150, r, 82, y, h, mat);
			band(q, 170. * side, 20, r, 82, y, h, mat);
		}
		// Inside edge of the gallery. Leave the entire central well open.
		band(q, 90. * side, 180, WALK, 71, ABOVE, 0.62, WHITE);
		band(q, 90. * side, 180, 10.26, 82, ABOVE + 0.029, 0.044, tessera(0x255261));
		band(q, 90. * side, 180, 10.32, 99, ABOVE + 0.04, 0.055, GOLD);
		band(q, 90. * side, 180, 8.46, 99, ABOVE + 0.04, 0.055, GOLD);
		band(q, 90. * side, 180, 8., 96, ABOVE + 0.26, 0.31, INK);
		band(q, 90. * side, 180, 7.98, 97, ABOVE + 1.09, 0.12, GOLD);
		band(q, 90. * side, 180, 7.93, 98, ABOVE - 0.39, 0.09, LIGHT);
		for i in 0..16 {
			let p = polar(side * (i as f32 + 0.5) * 11.25, 7.86, ABOVE);
			q.beam(p, p + Vec3::Y * 1.05, 0.1, INK);
		}
		stair(q, side);
		for z in [-6.6, 0., 6.6] {
			let at = v(6.35 * side, 0., z);
			// Split supports lift the gallery above the aisles.
			for edge in [-1., 1.] {
				q.beam(at + Vec3::Z * edge * 0.27, at + v(0., 9.3, edge * 1.73), 0.53, INK);
				q.beam(
					at + v(-side * 0.31, 0., edge * 0.27),
					at + v(-side * 0.31, 9.3, edge * 1.73),
					0.076,
					GOLD,
				);
			}
			q.batter(at + Vec3::Y * 0.73, v(1.56, 1.46, 2.23), 0.76, WHITE);
			q.block(at + Vec3::Y * 1.49, v(1.27, 0.17, 1.88), COPPER);
			q.beam(at + Vec3::Y * 9., at + Vec3::Y * 5.22, 0.044, COPPER);
			q.instance(Form::Shard, at + Vec3::Y * 4.6, v(0.37, 1.35, 0.33), Quat::IDENTITY, LIGHT);
		}
		q.block(v(side * 2.22, 0.021, 8.9), v(0.65, 0.044, 17.8), tessera(0x216169));
		q.block(v(side * 1.85, 0.04, 8.9), v(0.078, 0.047, 17.8), GOLD);
	}
	band(q, 0., 36, 16.89, 86, 12.51, 2.69, CHALK);
	band(q, 0., 54, TREAD, 74, ABOVE, 0.62, WHITE);
	band(q, 180., 90, TREAD, 74, ABOVE, 0.62, WHITE);
	if matches!(plan.hall, EclipseHall::Sanctum | EclipseHall::Reliquary) {
		// A quiet basin catches the colour of the suspended sun.
		q.section(v(0., 0., -6.), 0., |q| {
			q.cylinder(Vec3::Y * 0.09, 4.18, 0.18, WHITE);
			q.cylinder(Vec3::Y * 0.245, 3.81, 0.14, INK);
			q.cylinder(Vec3::Y * 0.328, 3.57, 0.056, Finish::Pool.tint(0x196065));
			q.torus(Vec3::Y * 0.35, 3.61, 0.056, Quat::IDENTITY, GOLD);
			for i in -4i32..=4 {
				let h = 5.7 - i.abs() as f32 * 0.91;
				q.instance(
					Form::Shard,
					v(i as f32 * 0.47, h * 0.5 + 0.34, -0.25),
					v(0.32, h, 0.34),
					Quat::IDENTITY,
					if i == 0 { LIGHT } else { GOLD },
				);
			}
		});
	}
	q.light(v(0., 5., -4.), 0xffad5e, 34000., 14.);
	q.light(v(0., 6.8, 7.), 0xffe3ac, 42000., 16.);
	apse(q);
	portal(q, stone);
	q.view("eclipse-nave", v(0., 1.65, 11.6), v(0., 9.1, -5.), 1.36);
	q.view("eclipse-steps", polar(18., 12.42, 1.64), polar(48., 12.35, 3.76), 1.22);
	q.view("eclipse-stair", polar(110., 12.41, 1.62 + RISE * 42.), polar(141., 12.3, 10.3), 1.19);
	q.view("eclipse-aisle", v(9.8, 1.66, 0.8), v(0., 4.28, -5.6), 1.31);
	q.view("eclipse-return", v(-2.3, ABOVE + 1.63, -12.7), v(1., 7., 3.), 1.37);
	q.view("eclipse-mirror", v(-3., 1.62, 1.5), v(1., 2., -6.), 1.23);
}

fn apse(q: &mut Quarter) {
	// Overlapping leaves darken the back of the nave behind the brass
	// reeds. Each panel is pitched independently to catch a different wash.
	band(q, 180., 76, 14.51, 96, 9.17, 9.17, INK);
	for i in -8i32..=8 {
		let a = i as f32 * 4.;
		let z = polar(180. + a, 13.87, 0.);
		let h = 8.52 - (i.abs() % 4) as f32 * 0.72;
		let turn = Quat::from_rotation_y((a + 14.).to_radians());
		q.rot(
			z + Vec3::Y * (9.14 - h * 0.5),
			v(0.96, h, 0.21),
			turn,
			tessera(if i % 3 == 0 { 0x1c4454 } else { 0x286568 }),
		);
		let p = z + turn * v(0.42, 9.1, 0.14);
		q.beam(p, p - Vec3::Y * (h + 0.56), 0.087, GOLD);
		q.instance(Form::Shard, p - Vec3::Y * (h + 0.48), v(0.15, 0.47, 0.15), turn, LIGHT);
	}
	for s in [-1., 1.] {
		for i in 0..5 {
			let a = s * (34. + 22. * i as f32);
			let top = ABOVE - 0.38;
			let foot = 0.9 + 1.98 * i as f32;
			let turn = Quat::from_rotation_y(a.to_radians());
			let p = polar(a, 14.32, (foot + top) * 0.5);
			q.rot(p, v(2.53, top - foot, 0.18), turn, Finish::Brocade.tint(0x863e34));
			for side in [-1., 1.] {
				q.rot(p + turn * v(side * 1.14, 0., -0.1), v(0.069, top - foot, 0.05), turn, GOLD);
			}
			q.rot(
				p + turn * v(0., (foot - top) * 0.5 + 0.5, -0.1),
				v(0.56, 0.56, 0.08),
				turn * Quat::from_rotation_z(PI * 0.25),
				GOLD,
			);
		}
	}
}

fn stair(q: &mut Quarter, side: f32) {
	for k in 0..STEPS {
		let y = (k + 1) as f32 * RISE;
		let a = side * (28. + 2. * k as f32);
		band(q, a, 2, TREAD, 74, y, 0.42, if k % 6 == 0 { WHITE } else { flagstone(0xbb9873) });
		band(q, a, 2, 11.16, 96, y + 0.023, 0.44, INK);
	}
	for i in 0..18 {
		let a = side * (27. + 6. * i as f32);
		let p = polar(a, 10.98, i as f32 * RISE * 3.);
		let end = polar(a + side * 6., 10.98, (i + 1) as f32 * RISE * 3.);
		q.beam(p + Vec3::Y * 1.11, end + Vec3::Y * 1.11, 0.12, GOLD);
		q.beam(p + Vec3::Y * 0.23, end + Vec3::Y * 0.23, 0.24, INK);
		q.beam(p, p + Vec3::Y * 1.12, 0.093, COPPER);
	}
	// Guard the top of the void alongside the ascending flight.
	band(q, side * 80., 106, 10.78, 98, ABOVE + 0.24, 0.29, INK);
	band(q, side * 80., 106, 10.78, 98, ABOVE + 1.04, 0.11, GOLD);
	for k in 0..=12 {
		let p = polar(side * (27. + 8.8 * k as f32), 10.67, ABOVE);
		q.beam(p, p + Vec3::Y, 0.084, INK);
	}
	// Do not leave the upper landing open over the first tread.
	let a = polar(side * 27., 10.7, ABOVE);
	let b = polar(side * 27., 14.6, ABOVE);
	q.beam(a + Vec3::Y, b + Vec3::Y, 0.14, GOLD);
	q.beam(b, b + Vec3::Y, 0.16, INK);
}

fn portal(q: &mut Quarter, stone: u32) {
	// The tall cut in the drum is lined with receding stone and enamel.
	for (r, h, z, d, inner, mat) in [
		(9.4, 12.87, 16., 3.6, 76, WHITE),
		(8.8, 12.1, 17.86, 0.25, 97, GOLD),
		(7.33, 10.37, 16., 4.03, 85, INK),
		(6.35, 8.99, 16.1, 4.14, 91, COPPER),
		(5.88, 8.54, 16., 4.56, 72, stone),
		(4.41, 6.34, 16.2, 4.55, 91, JADE),
	] {
		q.arc(v(0., 0., z), v(r, h, d), Quat::IDENTITY, 180, inner, mat);
	}
	for i in -17..=17 {
		let a = i as f32 * PI / 36.;
		let p = |r: f32, y: f32| v(a.sin() * r, a.cos() * y, 18.02);
		q.beam(p(6.31, 9.), p(7.27, 10.3), 0.26, if i % 3 == 0 { GOLD } else { tessera(0x26746f) });
	}
	for s in [-1., 1.] {
		q.section(v(s * 4.14, 0., 16.2), s * 0.37, |q| {
			q.block(v(0., 2.98, -1.48), v(0.31, 5.96, 3.), INK);
			for i in 0..7 {
				q.block(v(-s * 0.169, 3., -0.21 - i as f32 * 0.43), v(0.061, 5.82, 0.11), GOLD);
			}
		});
		// The narrow split at the crown repeats on the bridge pylons.
		q.instance(
			Form::Shard,
			v(s * 7.44, 6.27, 17.78),
			v(1.14, 12.54, 1.43),
			Quat::from_rotation_z(s * 0.18),
			WHITE,
		);
	}
	q.beam(v(0., 12.1, 18.2), v(0., 7.6, 18.2), 0.089, COPPER);
	q.instance(Form::Shard, v(0., 8.39, 18.46), v(0.97, 2.69, 0.53), Quat::IDENTITY, GOLD);
}
