use super::*;
use PodSkin::*;

fn skin(q: &mut Quarter, p: Pod, form: PodSkin, finish: u32) {
	q.instance(Form::Pod(form), Vec3::ZERO, v(p.r, 1., p.r), Quat::IDENTITY, finish);
}

pub(super) fn shell(q: &mut Quarter, p: Pod) {
	let bottom = -RISE * p.levels as f32;
	let foot = v(0., bottom, 0.);
	q.cone(foot - Vec3::Y * 9., p.r * 0.44, p.r * 0.263, 16., basalt(0x705448));
	q.section(foot, 0., |q| {
		skin(q, p, Keel, Finish::Slate.tint(0x684755));
		skin(q, p, Lace, AMBER);
		q.cone(Vec3::NEG_Y * 1.82, p.r * 0.271, p.r * 0.38, 0.78, INK);
		q.cylinder(Vec3::NEG_Y * 2.14, p.r * 0.29, 0.13, AMBER);
		for j in 0..9 {
			let d = ray(j as f32 * TAU / 9.);
			q.beam(d * p.r * 0.28 - Vec3::Y * 2., d * p.r * 0.89 - Vec3::Y * 0.24, 0.18, JADE);
		}
	});
	for level in 1..=p.levels {
		q.section(Vec3::NEG_Y * RISE * level as f32, 0., |q| gallery(q, p, level));
	}
	// The upper canopy is a continuous flared membrane. Load-bearing
	// ribs rise inside the ring road, leaving the outer walk unobstructed.
	skin(q, p, Shade, Finish::Brocade.tint(if p.levels == 2 { 0xdec5a0 } else { 0xcfc1a6 }));
	skin(q, p, Rim, AMBER);
	for j in 0..9 {
		let a = TAU * (j as f32 + 0.5) / 9.;
		let dir = ray(a);
		let tip = Shade.section((j as f32 + 0.5) / 9.)[0] * v(p.r, 1., p.r);
		q.beam(dir * (p.r * 0.31) + Vec3::Y * 4.92, tip, 0.103, INK);
		q.group(Detail::Facade, |q| {
			let at = tip - Vec3::Y * (0.24 + 0.065 * (j % 3) as f32);
			q.beam(tip, at, 0.049, AMBER);
			q.ball(at, v(0.093, 0.18, 0.093), PEARL);
		});
		if j != 0 && j != 8 {
			let foot = dir * 3.14;
			q.beam(foot, dir * 2.05 + Vec3::Y * 4.72, 0.22, INK);
			q.beam(foot + Vec3::Y * 2.61, tip, 0.095, AMBER);
			q.batter(foot + Vec3::Y * 0.29, v(0.48, 0.58, 0.49), 0.69, JADE);
		}
	}
	q.arc_sail(v(-1.78, 3.63, 2.56), v(1.78, 3.63, 2.56), 0.96, 0.61, Finish::Linen.tint(p.dye));
	q.group(Detail::Facade, |q| {
		for j in -2..=2 {
			let at = v(j as f32 * 0.54, 2.91 + 0.093 * (j * j) as f32, 2.55);
			q.beam(at, at + Vec3::Y * 0.4, 0.043, AMBER);
			q.ball(at, v(0.066, 0.174, 0.066), PEARL);
		}
	});
}

fn gallery(q: &mut Quarter, p: Pod, level: u8) {
	let dye = if level == 1 { p.dye } else { 0x46405a };
	skin(q, p, Mantle, Finish::Enamel.tint(dye));
	skin(q, p, Hem, AMBER);
	skin(q, p, Brow, if level == 1 { BONE } else { JADE });
	// Bronze mullions run on the bias between the outer ledge and
	// the next floor. Leave the front open to the hanging balcony.
	let count = if p.id == HALL { 14 } else { 10 };
	let pitch = (TAU - 1.64) / count as f32;
	for i in 0..=count {
		let a = 0.82 + i as f32 * pitch;
		let tilt = if i % 2 == 0 { 0.055 } else { -0.055 };
		let base = ray(a) * (p.r * 0.855);
		let head = ray(a + tilt) * p.r * 0.96 + Vec3::Y * 3.79;
		q.beam(base, head, 0.19, INK);
		q.beam(base + ray(a) * 0.13, head + ray(a) * 0.1, 0.062, AMBER);
		if i % 2 == 0 {
			// A hooded light straddles the rising bronze mullion.
			let facing = Quat::from_rotation_y(a + tilt * 0.7);
			let at = ray(a + tilt * 0.7) * p.r * 0.974 + Vec3::Y * 2.14;
			q.group(Detail::Facade, |q| {
				q.instance(Form::Ellipsoid, at, v(0.39, 0.85, 0.24), facing, AMBER);
				q.instance(
					Form::Ellipsoid,
					at + facing * Vec3::Z * 0.119,
					v(0.277, 0.68, 0.177),
					facing,
					PEARL,
				);
			});
		}
		if i == count {
			continue;
		}
		// Stagger recessed screens and full-height openings by occupation.
		if (i + p.trade as usize + level as usize) % 3 != 0 {
			arc(
				q,
				1.79,
				p.r * 0.872,
				3.62,
				a + pitch * 0.5,
				pitch.to_degrees().ceil() as u16,
				98,
				if i % 3 == 1 {
					Finish::Linen.tint(0xd7b88a)
				} else {
					Finish::Window.tint(0x355262)
				},
			);
		}
	}
	arc(q, 0.32, p.r * 0.955, 0.64, 0., 100, 95, INK);
	arc(q, 1.01, p.r * 0.965, 0.11, 0., 100, 98, AMBER);
	for j in -5..=5 {
		let dir = ray(j as f32 * 0.165);
		q.beam(dir * p.r * 0.933 + Vec3::Y * 0.46, dir * p.r * 0.955 + Vec3::Y, 0.079, AMBER);
	}
	let sail = Finish::Linen.tint(if level == 2 { 0x9d4933 } else { dye });
	let half = p.r * 0.69;
	let left = v(-half, 3.68, p.r * 0.724);
	let right = v(half, 3.68, p.r * 0.724);
	q.arc_sail(left, right, 1.92, 0.72 + p.trade as f32 * 0.15, sail);
	q.beam(left, right, 0.082, INK);
	// Drying lengths, suspended vessels, carved shutters or a reading
	// screen face the orchard. These stay when the furniture unloads.
	for side in [-1., 1.] {
		q.section(v(side * p.r * 0.575, 0., p.r * 0.588), side * 0.75, |q| {
			if level == 2 || p.trade == 3 {
				for j in [-1., 0., 1.] {
					q.rot(
						v(j * 0.37, 1.91, 0.),
						v(0.29, 3.59, 0.14),
						Quat::from_rotation_y(0.52),
						WOOD,
					);
				}
			} else if p.trade == 1 {
				q.block(v(0., 0.47, 0.), v(1.74, 0.94, 0.7), JADE);
				for j in [-1., 1.] {
					q.instance(
						Form::Ware(Ware::Storage),
						v(j * 0.39, 0.94, 0.),
						v(0.36, 0.9 + j * 0.17, 0.36),
						Quat::IDENTITY,
						BONE,
					);
				}
			} else {
				let length = if p.trade == 0 { 0.86 } else { 1.48 };
				q.arc_sail(v(-0.74, 3.52, 0.), v(0.74, 3.52, 0.), 0.63, length, sail);
				q.beam(v(0., 2.61 - length, 0.), v(0., 3.63, 0.), 0.047, AMBER);
				q.ball(v(0., 2.61 - length, 0.), v(0.16, 0.32, 0.16), PEARL);
			}
		});
	}
}

pub(super) fn fit(q: &mut Quarter, p: Pod, level: u8) {
	let dye = Finish::Linen.tint(p.dye);
	let hall = p.id == HALL;
	// Warm glass set into the shaft repeats the rib spacing above.
	q.group(Detail::Circulation, |q| {
		for i in 0..9 {
			let a = i as f32 * TAU / 9.;
			let turn = Quat::from_rotation_y(a);
			let at = ray(a) * 1.023 + Vec3::Y * 1.92;
			q.instance(Form::Ellipsoid, at, v(0.232, 1.14, 0.102), turn, AMBER);
			q.instance(Form::Ellipsoid, at + ray(a) * 0.052, v(0.127, 0.88, 0.079), turn, PEARL);
		}
	});

	if level == 0 {
		// Seats face inwards in the public hall. Leave a clear circuit
		// around them and a gap at the head of the stair.
		if hall {
			for j in 1..10 {
				q.section(Vec3::ZERO, j as f32 * TAU / 10., |q| {
					q.group(Detail::Hall, |q| {
						q.batter(v(0., 0.26, 5.27), v(2.46, 0.52, 0.96), 0.94, WOOD);
						for x in [-0.53, 0.53] {
							q.instance(
								Form::Palm(PalmSkin::Cushion),
								v(x, 0.57, 5.27),
								v(0.98, 0.18, 0.79),
								Quat::IDENTITY,
								dye,
							);
						}
					});
				});
			}
		} else {
			q.group(Detail::Hall, |q| {
				for i in [2, 4, 6, 8] {
					q.section(Vec3::ZERO, TAU * i as f32 / 9., |q| {
						q.batter(v(0., 0.23, 3.46), v(1.39, 0.46, 0.72), 0.91, WOOD);
						q.instance(
							Form::Palm(PalmSkin::Cushion),
							v(0., 0.53, 3.46),
							v(1.27, 0.19, 0.68),
							Quat::IDENTITY,
							dye,
						);
					});
				}
			});
		}
		q.light(v(0., 2.52, 3.07), 0xffc47b, 1300., 6.);
		return;
	}
	if hall {
		// The archive's long balcony doubles as a reading room.
		q.group(Detail::Hall, |q| {
			q.instance(
				Form::Runner,
				v(0., 0.016, 6.33),
				v(5.81, 0.032, 5.89),
				Quat::IDENTITY,
				Finish::Sailcloth.tint(p.dye),
			);
			for s in [-1., 1.] {
				q.section(v(s * 2.35, 0., 6.58), s * FRAC_PI_2, |q| {
					q.batter(v(0., 0.21, 0.), v(3.73, 0.42, 0.88), 0.91, WOOD);
					for x in [-1.15, 0., 1.15] {
						q.instance(
							Form::Palm(PalmSkin::Cushion),
							v(x, 0.51, 0.),
							v(1.09, 0.22, 0.82),
							Quat::IDENTITY,
							dye,
						);
					}
				});
			}
			q.section(v(0., 0., 6.62), FRAC_PI_2, |q| {
				furniture::table(q);
				if level == 1 {
					furniture::scrolls(q)
				} else {
					furniture::meal(q)
				}
			});
		});
	}
	let radius = if hall { 7.26 } else { p.r - 1.98 };
	for (i, a) in [1.57, PI, -1.57].into_iter().enumerate() {
		q.section(ray(a) * radius, a, |q| {
			q.group(Detail::Workroom, |q| {
				q.instance(
					Form::Runner,
					v(0., 0.017, 0.),
					v(3.41, 0.034, 2.26),
					Quat::IDENTITY,
					Finish::Sailcloth.tint(if i == 1 { 0x2e6362 } else { p.dye }),
				);
				if level == 2 && i == 1 {
					q.batter(v(0., 0.23, 0.), v(2.66, 0.46, 1.49), 0.91, WOOD);
					q.instance(
						Form::Palm(PalmSkin::Cushion),
						v(0., 0.59, 0.),
						v(2.55, 0.32, 1.48),
						Quat::IDENTITY,
						dye,
					);
					q.block(v(0.87, 0.8, 0.), v(0.52, 0.18, 1.24), Finish::Linen.tint(0xe7d292));
					q.arc_sail(v(-1.67, 3.43, -0.97), v(1.67, 3.43, -0.97), 0.53, 1.06, dye);
				} else if i == 2 || (i == 1 && p.trade == 1) {
					q.batter(v(0., 0.52, 0.), v(2.52, 1.04, 0.86), 0.87, JADE);
					for k in [-1., 0., 1.] {
						q.instance(
							Form::Ware(if p.trade == 3 { Ware::Lamp } else { Ware::Flask }),
							v(0.77 * k, 1.04, 0.),
							v(0.32, 0.75 + k * 0.14, 0.32),
							Quat::IDENTITY,
							Finish::Enamel.tint(p.dye),
						);
					}
				} else if p.trade == 2 && level == 1 && i == 0 {
					for x in [-1.41, 1.41] {
						q.block(v(x, 1.53, 0.), v(0.16, 3.06, 0.26), WOOD);
					}
					for k in -4..=4 {
						let x = k as f32 * 0.29;
						q.block(
							v(x, 1.51, 0.),
							v(0.26, 2.81, 0.11),
							if k % 2 == 0 { dye } else { Finish::Linen.tint(0xe1b477) },
						);
					}
				} else {
					furniture::table(q);
					if (p.trade == 0 || p.trade == 3) && i == 0 || (hall && level == 1) {
						furniture::scrolls(q)
					} else {
						furniture::meal(q)
					}
				}
			});
			q.group(Detail::Fittings, |q| {
				q.beam(Vec3::Y * 3.69, Vec3::Y * 2.31, 0.052, AMBER);
				q.ball(Vec3::Y * 2.33, v(0.18, 0.26, 0.18), PEARL);
				q.torus(Vec3::Y * 2.33, 0.27, 0.041, Quat::IDENTITY, AMBER);
			});
		});
	}
	q.light(v(radius - 0.7, 2.32, 0.), 0xffc886, 1650., 6.2);
}
