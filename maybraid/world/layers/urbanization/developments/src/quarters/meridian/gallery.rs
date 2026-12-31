use super::*;
use apron::rail;
const DYES: [u32; 4] = [0x913830, 0x267773, 0xd29442, 0x515779];
const OAK: u32 = wood(0x794636);
pub(super) fn roof_size(b: Bay) -> Vec3 {
	v(20., b.lift, b.half * 2. - 1.12)
}

/// Local coordinates on the stretched veil, shared by the glass and its stays.
pub fn veil(u: f32, t: f32) -> Vec3 {
	let crest = (u * PI).sin().max(0.);
	v(u, crest * (0.95 - 0.19 * (t * PI).sin()) - 0.17 * u, t - 0.5)
}
pub const EAVE: Vec3 = Vec3::new(-1.41, 10.64, 0.);

fn canopy(q: &mut Quarter, b: Bay) {
	let at = |u, t| EAVE + veil(u, t) * roof_size(b);
	for t in [0., 0.5, 1.] {
		let z = at(0., t).z;
		if t != 0.5 {
			let p = v(18.59, 0., z);
			q.batter(p + Vec3::Y * 1.38, v(1.52, 2.76, 1.42), 0.77, DARK);
			q.beam(p + Vec3::Y * 2.62, at(1., t), 0.41, TEAL);
			q.beam(p + Vec3::Y * 5.37, at(0.81, t), 0.24, COPPER);
			q.beam(v(3., GALLERY, z), at(0., t), 0.43, TEAL);
			q.beam(v(3., GALLERY, z), at(0.3, t), 0.254, COPPER);
			q.block(v(3., GALLERY * 0.5, z), v(0.71, GALLERY, 0.71), INK);
		}
		q.group(Detail::Facade, |q| {
			for i in 0..16 {
				let u = i as f32 / 16.;
				q.beam(
					at(u, t),
					at(u + 1. / 16., t),
					if t == 0.5 { 0.106 } else { 0.237 },
					if t == 0.5 { COPPER } else { TEAL },
				);
			}
		});
	}
	for u in [0., 1.] {
		q.beam(at(u, 0.), at(u, 1.), 0.28, BRONZE);
	}
	let dye = Finish::Linen.tint(DYES[b.dye]);
	for z in [-1., 1.] {
		let a = at(1., 0.5);
		let d = at(1., 0.5 + z * 0.5);
		q.arc_sail(a, d, 1.66, 1.18, dye);
		for i in 1..6 {
			let t = i as f32 / 6.;
			let tip = a.lerp(d, t) - Vec3::Y * (4. * 1.18 * t * (1. - t));
			q.beam(tip, tip - Vec3::Y * 0.71, 0.051, COPPER);
			q.ball(tip - Vec3::Y * 0.72, v(0.108, 0.24, 0.108), LAMP);
		}
	}
}

pub(super) fn build(q: &mut Quarter, b: Bay) {
	let floor = |q: &mut Quarter, x: f32, x2: f32, z: f32, z2: f32| {
		q.block(v((x + x2) * 0.5, GALLERY - 0.216, (z + z2) * 0.5), v(x2 - x, 0.432, z2 - z), TEAL);
	};
	let h = b.half;
	// A strip of small tile marks the public side of the boarding walk.
	q.block(v(4.79, GALLERY + 0.019, 0.), v(2.26, 0.038, h * 2.), flagstone(0xb89572));
	for x in [3.71, 5.87] {
		q.block(v(x, GALLERY + 0.043, 0.), v(0.16, 0.023, h * 2.), tessera(0x307573));
		q.block(v(x + 0.104, GALLERY + 0.045, 0.), v(0.044, 0.023, h * 2.), COPPER);
	}
	for z in [0., h * 0.74, -h * 0.74] {
		q.block(v(4.79, GALLERY + 0.042, z), v(1.88, 0.023, 0.21), TEAL);
		for x in [-0.52, 0., 0.52] {
			q.rot(
				v(4.79 + x, GALLERY + 0.054, z),
				v(0.289, 0.026, 0.289),
				Quat::from_rotation_y(PI * 0.25),
				BRASS,
			);
		}
	}
	// The brackets tie the overhanging balcony back to the posts.
	for z in [-6.4, -2.32, 2.32, 6.4] {
		q.beam(v(2.96, 2.81, z), v(6.26, GALLERY - 0.49, z), 0.26, BRONZE);
		q.beam(v(2.98, 2.66, z), v(4.15, GALLERY - 0.53, z), 0.17, INK);
		q.block(v(6.48, GALLERY - 0.46, z), v(0.39, 0.41, 0.53), INK);
		q.block(v(6.7, GALLERY - 0.43, z), v(0.064, 0.16, 0.23), OPAL);
	}
	floor(q, -6.66, -4.35, -h, h);
	floor(q, -1.65, 6.72, -h, h);
	q.section(v(-3., 0., 0.), if b.turn > 0. { 0. } else { PI }, |q| {
		floor(q, -1.35, 1.35, -h, -6.);
		floor(q, -1.35, 1.35, 3.52, h);
		for i in 1..=28 {
			let at = v(0., i as f32 * 0.18, -6. + (i as f32 - 0.5) * 0.34);
			q.block(
				at - Vec3::Y * 0.117,
				v(2.71, 0.234, 0.342),
				if i % 4 == 0 { DARK } else { flagstone(0xbba078) },
			);
			q.block(at + v(0., -0.035, -0.172), v(2.63, 0.059, 0.02), COPPER);
		}
		for s in [-1., 1.] {
			let a = v(s * 1.23, 1., -6.);
			let d = v(s * 1.23, GALLERY + 1., 3.52);
			q.beam(a, d, 0.106, COPPER);
			q.beam(a - Vec3::Y * 1.23, d - Vec3::Y * 1.23, 0.275, INK);
			for k in 0..=7 {
				let p = a.lerp(d, k as f32 / 7.);
				q.beam(p, p - Vec3::Y * 1.24, 0.095, INK);
			}
			rail(q, v(s * 1.4, GALLERY, -6.), v(s * 1.4, GALLERY, 3.45));
		}
		rail(q, v(-1.38, GALLERY, -6.13), v(1.38, GALLERY, -6.13));
	});
	rail(q, v(6.57, GALLERY, -h), v(6.57, GALLERY, h));
	if b.z.abs() > 14. {
		let z = if b.z * b.side > 0. { h } else { -h };
		rail(
			q,
			v(-6.55, GALLERY, z - b.side.signum() * 0.01),
			v(6.6, GALLERY, z - b.side.signum() * 0.01),
		);
	}
	// Two different rooms share the same open shopfront and side doors.
	for y in [0., GALLERY] {
		q.section(Vec3::Y * y, 0., |q| {
			let dye = DYES[b.dye];
			q.block(
				v(-1.39, 2.27, 0.),
				v(0.31, 4.54, 13.38),
				if y == 0. { ashlar(0xa97d62) } else { BONE },
			);
			for s in [-1., 1.] {
				q.block(v(-0.59, 2.29, s * 6.55), v(1.82, 4.58, 0.34), DARK);
				q.block(v(2.82, 2.29, s * 6.55), v(0.66, 4.58, 0.54), TEAL);
				q.block(v(1.4, 4.16, s * 6.55), v(2.32, 0.87, 0.41), COPPER);
				for j in [2.32, 6.39] {
					let p = v(2.91, 0., j * s);
					q.batter(p + Vec3::Y * 2.27, v(0.61, 4.54, 0.66), 0.68, TEAL);
					q.block(p + Vec3::Y * 0.46, v(0.77, 0.92, 0.77), BRONZE);
					q.ball(p + v(0.33, 2.51, 0.), v(0.131, 0.54, 0.144), LAMP);
				}
				q.block(v(2.9, 0.45, 4.31 * s), v(0.35, 0.9, 3.85), BONE);
				q.block(v(2.9, 0.93, 4.31 * s), v(0.52, 0.074, 3.83), COPPER);
				q.arc_sail(
					v(3.57, 4.26, 2.29 * s),
					v(3.57, 4.26, 6.42 * s),
					1.83,
					1.02,
					Finish::Linen.tint(dye),
				);
				if y > 0. {
					q.block(
						v(2.86, 2.22, s * 4.36),
						v(0.118, 2.54, 3.63),
						Finish::Window.tint(0x315665),
					);
				}
			}
			q.arc(
				v(2.91, 1.56, 0.),
				v(2.43, 2.97, 0.61),
				Quat::from_rotation_y(FRAC_PI_2),
				180,
				85,
				BRONZE,
			);
			q.arc(
				v(3.216, 1.56, 0.),
				v(2.19, 2.77, 0.069),
				Quat::from_rotation_y(FRAC_PI_2),
				180,
				96,
				OPAL,
			);
			q.block(v(0.77, 4.54, 0.), v(5.03, 0.27, 13.58), OAK);
			q.instance(
				Form::Runner,
				v(1.51, 0.022, 0.),
				v(1.77, 0.044, 13.1),
				Quat::IDENTITY,
				Finish::Sailcloth.tint(dye),
			);
		});
	}
	// Stagger the heavy roof edge behind the light canopy.
	q.batter(v(0.74, 9.99, 0.), v(5.8, 0.83, 14.15), 0.87, TEAL);
	q.block(v(0.73, 10.42, 0.), v(5.19, 0.18, 12.67), BRONZE);
	canopy(q, b);
}

pub(super) fn customs(q: &mut Quarter, side: f32) {
	q.section(v(side * 25., 0., 18.), 0., |q| {
		q.block(v(0., GALLERY - 0.24, 0.), v(18.68, 0.48, 16.), TEAL);
		rail(q, v(-9.19, GALLERY, 7.84), v(9.19, GALLERY, 7.84));
		rail(q, v(-9.18 * side, GALLERY, -7.91), v(-9.18 * side, GALLERY, 7.84));
		rail(q, v(-4.97 * side, GALLERY, -7.89), v(9.1 * side, GALLERY, -7.89));
		for s in [-1., 1.] {
			for z in [-5., 5.] {
				let p = v(s * 5.98, 0., z);
				q.batter(p + Vec3::Y * 6.4, v(2.4, 12.8, 2.1), 0.62, basalt(0x684e44));
				q.block(p + Vec3::Y * 1.28, v(2.63, 2.56, 2.34), ashlar(0xb48360));
				q.block(p + Vec3::Y * 2.61, v(2.67, 0.157, 2.39), COPPER);
				q.beam(p + v(0., 2.98, 1.12), p + v(-s * 0.41, 11.9, 1.), 0.16, BRASS);
				q.ball(p + v(0., 3.94, 1.25), v(0.16, 0.46, 0.22), OPAL);
			}
			for y in [0., GALLERY] {
				q.block(v(s * 6.04, y + 2.14, 0.), v(0.74, 4.28, 8.42), TEAL);
				q.block(
					v(s * 5.6, y + 2.44, 0.),
					v(0.21, 2.67, 7.52),
					Finish::Window.tint(0x2e5366),
				);
				q.block(v(s * 3.67, y + 2.25, -5.), v(3.71, 4.51, 0.75), ashlar(0x935b45));
			}
			let spine = v(s * 6.38, 11., -5.);
			q.instance(
				Form::Shard,
				spine + Vec3::Y * 3.,
				v(2.62, 9. + side * s * 2., 2.98),
				Quat::IDENTITY,
				TEAL,
			);
			q.beam(spine, spine + v(s * 0.51, 10., 0.), 0.163, COPPER);
		}
		for y in [0., GALLERY] {
			q.arc(v(0., y + 0.89, 5.), v(5.46, 3.98, 1.37), Quat::IDENTITY, 180, 85, TEAL);
			q.arc(v(0., y + 0.89, 5.7), v(5.39, 3.92, 0.12), Quat::IDENTITY, 180, 96, COPPER);
			q.instance(
				Form::Runner,
				v(0., y + 0.025, 0.),
				v(3.25, 0.05, 12.73),
				Quat::IDENTITY,
				Finish::Sailcloth.tint(0x853834),
			);
		}
		for s in [-1., 1.] {
			let x = 6. * s;
			// Tie the two shallow verandas into the masonry piers.
			q.beam(v(x, 2.24, 5.75), v(x, 4.62, 7.51), 0.41, BRONZE);
			q.block(v(x, 4.67, 6.92), v(0.55, 0.3, 2.14), INK);
			q.arc_sail(
				v(x, 9.69, 5.75),
				v(x, 9.69, -5.75),
				4.01,
				1.69,
				Finish::Linen.tint(if side > 0. { 0xad5234 } else { 0x2a696a }),
			);
			for z in [-4., -2., 0., 2., 4.] {
				q.beam(v(x, 9.87, z), v(x + 2. * s, 8.47, z), 0.087, BRONZE);
				q.ball(v(x + 2. * s, 8.39, z), v(0.109, 0.204, 0.109), LAMP);
			}
		}
		q.vault(v(0., 10., 0.), v(16.1, 3.21, 12.18), TEAL);
		for z in [-6., -3., 0., 3., 6.] {
			q.arc(v(0., 10., z), v(8.26, 3.5, 0.28), Quat::IDENTITY, 180, 91, COPPER);
		}
		for z in [-3., 0., 3.] {
			q.beam(v(0., 4.81, z), v(0., 3.33, z), 0.056, BRONZE);
			q.ball(v(0., 3.29, z), v(0.23, 0.47, 0.23), LAMP);
			q.torus(v(0., 3.32, z), 0.47, 0.057, Quat::IDENTITY, COPPER);
		}
	});
}
pub(super) fn furnish(q: &mut Quarter, bay: Option<Bay>, upper: bool) {
	let trade = match bay {
		Some(b) if upper => (b.work + 2) % 4,
		Some(b) => b.work,
		None => {
			if upper {
				1
			} else {
				2
			}
		}
	};
	let width = if bay.is_some() { 0. } else { 3.65 };
	for s in [-1., 1.] {
		let x = if bay.is_some() { -0.34 } else { width * s };
		q.section(
			v(x, 0., if bay.is_some() { 3.19 * s } else { 0. }),
			if bay.is_some() { FRAC_PI_2 } else { -s * FRAC_PI_2 },
			|q| {
				q.group(Detail::Workroom, |q| {
					furniture::table(q);
					match trade {
						0 => {
							for i in -2..=2 {
								let p = v(i as f32 * 0.59, 1.26, 0.);
								q.instance(
									Form::Frustum(720),
									p,
									v(0.235, 0.69, 0.235),
									Quat::from_rotation_z(0.19 * i as f32),
									INK,
								);
								q.torus(p + Vec3::Y * 0.18, 0.267, 0.042, Quat::IDENTITY, COPPER);
							}
						}
						1 => furniture::meal(q),
						2 => furniture::scrolls(q),
						_ => {
							for i in [-1., 0., 1.] {
								q.instance(
									Form::Ware(Ware::Storage),
									v(i * 1.03, 0.94, 0.),
									v(0.38, 1.13 + i * 0.23, 0.38),
									Quat::IDENTITY,
									Finish::Enamel.tint(0x347679),
								);
							}
						}
					}
					if bay.is_none() || upper {
						q.batter(v(0., 0.23, 1.19), v(2.97, 0.46, 0.44), 0.87, OAK);
					}
				});
				q.group(Detail::Fittings, |q| {
					q.beam(Vec3::Y * 4.4, Vec3::Y * 2.36, 0.05, COPPER);
					q.ball(Vec3::Y * 2.35, v(0.17, 0.37, 0.17), LAMP);
					for x in [-1.52, 1.52] {
						q.block(v(x, 2.22, -0.92), v(0.14, 4.44, 0.21), BRONZE);
						q.block(v(x, 0.17, -0.92), v(0.28, 0.34, 0.29), TEAL);
					}
					for i in 0..3 {
						q.block(v(0., 2.4 + i as f32 * 0.57, -0.83), v(3.36, 0.093, 0.32), OAK);
						for j in -2..=2 {
							q.block(
								v(j as f32 * 0.56, 2.63 + i as f32 * 0.57, -0.81),
								v(0.43, 0.38, 0.269),
								if (i + j) % 2 == 0 { TEAL } else { BRONZE },
							);
						}
					}
				});
			},
		);
	}
	q.light(v(0., 3., 0.), 0xffc487, 2350., 7.);
}
