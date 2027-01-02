use super::*;
use apron::rail;

pub(super) fn build(q: &mut Quarter, plan: MeridianPlan, vault: MeridianVault, gate: bool) {
	let crossings = plan.crossings();
	let dx = plan.offset();
	let dz = plan.extension();
	let count = 11 + (dz / 5.) as usize;
	for i in 0..count {
		let z = 5. - 5. * i as f32;
		let open = crossings.contains(&z);
		match vault {
			MeridianVault::Long => long::station(q, i, z, crossings),
			MeridianVault::Marble => marble::station(q, i, z, open),
			MeridianVault::Ochre => ochre(q, i, z, open),
		}
		for s in [-1., 1.] {
			let guide = if vault == MeridianVault::Ochre { 10. } else { 2.85 };
			for (x, w, finish) in
				[(guide, 0.61, TEAL), (guide - 0.43, 0.093, COPPER), (guide + 0.43, 0.093, COPPER)]
			{
				q.block(v(x * s, 0.018, z), v(w, 0.042, 4.99), finish);
			}
			for j in 0..3 {
				q.block(
					v(guide * s, 0.044, z + 1.6 * (j as f32 - 1.)),
					v(0.32, 0.024, 0.42),
					if open { OPAL } else { LAMP },
				);
			}
			q.section(Vec3::X * (s * dx), 0., |q| {
				if open && plan.is_long() {
					long::hall(q, s, z);
				} else if open {
					let x = s * 27.;
					q.block(v(x, GALLERY - 0.23, z), v(16.6, 0.46, 4.98), TEAL);
					// The open strip joins both galleries to the inner walk.
					for side in [-1., 1.] {
						let shaft = vault == MeridianVault::Marble;
						if shaft && side < 0. && (z == 0. || z == -5.) {
							rail(q, v(s * 19.9, GALLERY, z - 2.34), v(s * 24., GALLERY, z - 2.34));
							rail(
								q,
								v(s * 28.7, GALLERY, z - 2.34),
								v(s * 34.45, GALLERY, z - 2.34),
							);
							continue;
						}
						rail(
							q,
							v(s * 19.9, GALLERY, z + side * 2.34),
							v(s * 34.45, GALLERY, z + side * 2.34),
						);
						if shaft && (z == -5. || z == -15.) {
							continue;
						}
						q.beam(
							v(s * 21., 10.53, z + side * 2.32),
							v(s * 32.4, 10.53, z + side * 2.32),
							0.28,
							BRONZE,
						);
						q.block(v(s * 26.7, 10.41, z + side * 2.32), v(9.84, 0.14, 0.16), OPAL);
					}
				} else {
					let in_hall = plan.is_long() && crossings.iter().any(|&c| (z - c).abs() <= 5.);
					if !in_hall {
						for x in [19.53, 34.42] {
							rail(q, v(s * x, GALLERY, z - 2.47), v(s * x, GALLERY, z + 2.47));
						}
					}
					let p = v(s * 19., 0., z);
					q.batter(p + Vec3::Y * 2.32, v(2.05, 4.64, 2.57), 0.59, DARK);
					q.beam(p + Vec3::Y * 1.1, p + v(-s * 2.68, 4.68, 0.), 0.58, COPPER);
					q.block(p + v(-s * 1.01, 2.31, 0.), v(0.16, 1.97, 0.24), OPAL);
				}
			});
		}
	}
	for s in [-1., 1.] {
		q.section(Vec3::X * (s * dx), 0., |q| {
			q.block(
				v(17.87 * s, GALLERY - 0.255, -18.75 - dz * 0.5),
				v(3.94, 0.51, 57.5 + dz),
				TEAL,
			);
			q.block(
				v(17.9 * s, GALLERY + 0.02, -18.75 - dz * 0.5),
				v(2.84, 0.04, 57.5 + dz),
				flagstone(0x997f66),
			);
			for j in 0..count {
				q.block(
					v(17.9 * s, GALLERY + 0.044, 5. - j as f32 * 5.),
					v(2.81, 0.02, 0.28),
					if crossings.contains(&(5. - j as f32 * 5.)) {
						tessera(0x368177)
					} else {
						BRONZE
					},
				);
			}
			rail(q, v(s * 16.04, GALLERY, -47.4 - dz), v(s * 16.04, GALLERY, 9.76));
			rail(q, v(s * 16.04, GALLERY, -47.36 - dz), v(s * 19.7, GALLERY, -47.36 - dz));
			rail(q, v(s * 19.56, GALLERY, 7.5), v(s * 19.56, GALLERY, 9.94));
			rail(q, v(-dx * s, 0., -53.75 - dz), v(s * 47.9, 0., -53.75 - dz));
			rail(q, v(s * 47.87, 0., -53.75 - dz), v(s * 47.87, 0., -48. - dz));
			if s > 0. {
				rail(q, v(7.07 - dx, 0., 31.8), v(25. - dx, 0., 31.8));
				rail(q, v(31. - dx, 0., 31.8), v(47.93, 0., 31.8));
			} else if gate {
				let x = FREIGHT_GATE + dx;
				rail(q, v(s * (7.07 - dx), 0., 31.8), v(x + 5., 0., 31.8));
				rail(q, v(x - 5., 0., 31.8), v(s * 47.93, 0., 31.8));
			} else {
				rail(q, v(s * (7.07 - dx), 0., 31.8), v(s * 47.93, 0., 31.8));
			}
			for z in [-48. - dz, 30.] {
				rail(q, v(s * 48., 0., z), v(s * 62.83, 0., z));
			}
		});
	}
	if vault == MeridianVault::Ochre {
		face(q);
	}
}

fn face(q: &mut Quarter) {
	// A staggered fan of large fired voussoirs around the existing
	// stone arch. Narrow brass veins separate them from the deep soffit.
	for (r, t, mat) in
		[(0.69, 96, COPPER), (0.76, 92, TEAL), (0.79, 99, LAMP), (0.985, 98, COPPER), (1., 99, INK)]
	{
		q.arc(v(0., 0., 7.61), v(33. * r, 58. * r, 0.37), Quat::IDENTITY, 180, t, mat);
	}
	// Points follow the ellipse in world space. Rotating a non-uniform
	// sector would shear adjacent joints away from the face.
	for i in 0..=48 {
		let a = (i as f32 - 24.) * PI / 48.;
		let point = |r: f32| v(a.sin() * 33. * r, a.cos() * 58. * r, 7.87);
		let wide = i % 4 == 0;
		q.beam(
			point(if wide { 0.68 } else { 0.79 }),
			point(0.997),
			if wide { 0.4 } else { 0.135 },
			if wide { BRONZE } else { INK },
		);
		if i < 48 {
			let t = a + PI / 96.;
			let at = |r: f32| v(t.sin() * 33. * r, t.cos() * 58. * r, 7.92);
			q.beam(
				at(0.708),
				at(if i % 3 == 0 { 0.761 } else { 0.736 }),
				0.34,
				if i % 3 == 0 { OPAL } else { BRASS },
			);
			if i % 4 == 1 || i % 4 == 2 {
				let top = point(0.97);
				let low = at(if i % 4 == 1 { 0.87 } else { 0.81 });
				let far = v((a + PI / 48.).sin() * 32., (a + PI / 48.).cos() * 56.26, 7.87);
				q.beam(top, low, 0.24, TEAL);
				q.beam(low, far, 0.24, TEAL);
			}
		}
	}
	// A keel hung from the crown sits entirely above the flight line.
	q.instance(Form::Shard, v(0., 48.4, 8.39), v(6.2, 18.7, 3.76), Quat::from_rotation_z(PI), TEAL);
	for s in [-1., 1.] {
		q.beam(v(0., 38.2, 10.12), v(3.17 * s, 52.7, 9.92), 0.31, COPPER);
		q.beam(v(0., 42.7, 10.25), v(1.81 * s, 52.6, 10.32), 0.128, LAMP);
	}
	q.ball(v(0., 48.5, 10.35), v(0.64, 2.11, 0.4), OPAL);
}

fn ochre(q: &mut Quarter, i: usize, z: f32, open: bool) {
	let cut = if open { 144 } else { 180 };
	let r = if i % 5 == 0 { 1. } else { 0.949 };
	let main = if i % 5 == 0 { ashlar(0xc09d79) } else { basalt(0x706066) };
	q.arc(v(0., 0., z), v(33. * r, 58. * r, 5.), Quat::IDENTITY, cut, 67, main);
	for (width, h, d, dz, ratio, finish) in [
		(22.6, 39.44, 0.64, 2.14, 94, INK),
		(21.47, 37.35, 0.23, 2.36, 98, COPPER),
		(21.11, 36.96, 0.16, 2.38, 99, if open { OPAL } else { LAMP }),
		(22.16, 38.93, 0.36, -1.78, 96, TEAL),
	] {
		q.arc(v(0., 0., z + dz), v(width * r, h * r, d), Quat::IDENTITY, cut, ratio, finish);
	}
	for s in [-1., 1.] {
		let h = 42. - i as f32 * 1.81;
		let base = if open { 11.5 } else { 0. };
		q.batter(v(s * 30., (h + base) * 0.5, z), v(8.1, h - base, 4.72), 0.48, basalt(0x65514a));
		q.blade(v(s * 30., h, z), v(1.66, 9.41, 1.66), Quat::from_rotation_z(0.17 * s), BRONZE);
	}
}
