//! The outer masts tension a ring of coloured sails. Hanging lengths
//! inside the court mark the two public stairs.
use super::*;
pub(super) fn build(q: &mut Quarter, p: RingPlan) {
	let silk = |i| Finish::Sailcloth.tint(p.dye(i));
	let crown = 21.6 + 2.4 * p.roll(37);
	q.torus(Vec3::Y * crown, 6.2, 0.24, Quat::IDENTITY, BRONZE);
	q.torus(Vec3::Y * (crown - 0.54), 6.2, 0.08, Quat::IDENTITY, LIGHT);
	q.torus(Vec3::Y * 19.4, 4.86, 0.16, Quat::IDENTITY, DARK);
	for i in 0..20u8 {
		let a = i as f32 * 18. + 9.;
		q.section(Vec3::ZERO, a.to_radians(), |q| {
			let tall = i % 5 == 1 || i % 5 == 3;
			let h = if tall {
				24. + p.roll(410 + i as u32) * 4.
			} else {
				18.8 + p.roll(460 + i as u32) * 2.4
			};
			let at = v(0., 0., 23.37);
			// Glazed shoes, paired angled jaws and small brass lintels.
			post(q, at, h);
			for j in 0..3 {
				let y = j as f32 * H;
				for s in [-1., 1.] {
					q.beam(
						at + v(0., y + 2.42, 0.),
						at + v(s * 2.65, y + 4.19, -0.4),
						0.21,
						PATINA,
					);
					q.beam(
						at + v(0., y + 2.01, 0.24),
						at + v(s * 2.65, y + 4.08, -0.12),
						0.073,
						GOLD,
					);
				}
				q.batter(at + v(0., y + 0.72, 0.51), v(1.24, 1.49, 0.87), 0.68, BONE);
			}
			if tall {
				for x in [-1., 1.] {
					let foot = at + v(x * 0.48, 0., 1.45);
					let turn = Quat::from_rotation_x(-0.048) * Quat::from_rotation_z(x * 0.009);
					let height = h + if x > 0. { 1. } else { 4.4 };
					q.instance(
						Form::Shard,
						foot + turn * Vec3::Y * height * 0.5,
						v(0.96, height, 1.82),
						turn,
						if x > 0. { BONE } else { DARK },
					);
					q.beam(foot + Vec3::Z * 0.96, at + v(x * 0.36, h - 3.54, 1.06), 0.12, GOLD);
				}
			}
			let top = v(0., h, 23.37);
			let inner = v(0., crown, 6.2);
			q.beam(top, inner, 0.135, BRONZE);
			q.beam(inner, v(0., 19.4, 4.86), 0.106, BRONZE);
			q.beam(inner, inner - Vec3::Y * 0.57, 0.08, BRONZE);
			let sag = if tall { 3.64 } else { 2.45 };
			q.arc_sail(
				inner,
				top,
				if tall { 4.18 } else { 3.5 },
				sag,
				if i % 3 == 0 { Finish::Sailcloth.tint(0xf5d29b) } else { silk(i / 2) },
			);
			q.beam(top - Vec3::X * 2.19, top + Vec3::X * 2.19, 0.12, DARK);
			q.beam(inner - Vec3::X * 2.11, inner + Vec3::X * 2.11, 0.098, GOLD);
			// Above the circulation line a small lamp is hung at each sector.
			let lamp = v(0., 16.7, 11.7);
			q.beam(lamp, v(0., 19.4, 4.86), 0.056, GOLD);
			q.ball(lamp, v(0.22, 0.47, 0.22), LIGHT);
			if i % 5 == 2 {
				banner(q, 5.96, 19.4, 12.46, 2.86, silk(i));
			} else if tall {
				banner(q, 24.65, h - 1.7, 10.82, 3.83, Finish::Brocade.tint(p.dye(i / 2)));
			}
		});
	}
	for j in 0..4 {
		q.section(Vec3::Y * ROOF, (j as f32 + 0.5) * FRAC_PI_2, |q| {
			q.cylinder(v(0., 0.04, 17.3), 3.37, 0.09, Finish::Brocade.tint(p.dye(38 + j)));
			for s in [-1., 1.] {
				q.section(v(0., 0.09, 17.3 + s * 1.49), 0., |q| {
					q.block(v(0., 0.245, 0.), v(3.61, 0.49, 0.83), wood(0x754438));
					q.block(v(0., 0.51, 0.), v(3.71, 0.12, 0.91), cloth(0xd49e52));
				});
				q.cylinder(v(3.12 * s, 0.46, 17.3), 0.83, 0.92, DARK);
				q.cylinder(v(3.12 * s, 0.95, 17.3), 0.85, 0.09, GOLD);
				q.trees.push(q.point(v(3.12 * s, 0.98, 17.3)));
			}
			q.cylinder(v(0., 0.29, 17.3), 0.83, 0.45, BRONZE);
			q.cylinder(v(0., 0.55, 17.3), 0.96, 0.13, BONE);
		});
	}
	for s in [-1., 1.] {
		q.section(Vec3::ZERO, if s > 0. { 0. } else { PI }, |q| {
			for x in [-1., 1.] {
				let foot = v(x * 4.72, 0., 24.32);
				q.batter(foot + Vec3::Y * 4.56, v(1.96, 9.13, 2.22), 0.74, BONE);
				q.block(foot + v(0., 3.11, 0.98), v(0.84, 6.23, 0.51), DARK);
				q.block(foot + v(0., 5., 1.29), v(0.133, 9.1, 0.12), GOLD);
			}
			for (r, h, w, m) in
				[(5.47, 8.42, 1.87, BONE), (4.98, 7.94, 2., DARK), (4.39, 7.32, 2.07, GOLD)]
			{
				q.arc(
					v(0., 5.4, 24.32),
					v(r, h, w),
					Quat::IDENTITY,
					180,
					if m == GOLD { 97 } else { 87 },
					m,
				);
			}
			q.arc_sail(v(0., 6.22, 23.1), v(0., 7.63, 29.4), 6.71, 1.46, silk(45));
			for x in [-3.35, 3.35] {
				q.beam(v(x, 0., 29.4), v(x, 8.17, 29.4), 0.14, BRONZE);
				q.beam(v(x, 7.63, 29.4), v(x.signum() * 4.53, 10.34, 24.32), 0.08, BRONZE);
			}
		});
	}
	q.view("ring-feast", ray(24., 13.38, ROOF + 1.62), ray(46., 17.25, ROOF + 1.67), 1.37);
	q.view("ring-sky", v(5.91, 1.62, 0.), v(4.15, 20., 0.), 1.38);
}
fn banner(q: &mut Quarter, r: f32, top: f32, drop: f32, w: f32, mat: u32) {
	let a = v(0., top, r);
	q.beam(a - Vec3::X * (w * 0.54), a + Vec3::X * (w * 0.54), 0.14, BRONZE);
	q.beam(a, a - Vec3::Z * 1.21, 0.12, GOLD);
	for i in -2i32..=2 {
		let length = drop - 0.87 * i.abs() as f32;
		let p = a + Vec3::X * (w * i as f32 / 5.);
		let rot = Quat::from_rotation_x(FRAC_PI_2);
		q.instance(
			Form::Sail(0),
			p - Vec3::Y * (length * 0.5),
			v(w * 0.224, 0.68 + 0.13 * i as f32, length),
			rot,
			mat,
		);
		let tip = p - Vec3::Y * length;
		q.block(tip, v(w * 0.2, 0.14, 0.11), GOLD);
		q.beam(tip, tip - Vec3::Y * 0.49, 0.04, GOLD);
		q.instance(Form::Shard, tip - Vec3::Y * 0.64, v(0.135, 0.43, 0.14), Quat::IDENTITY, LIGHT);
	}
}
