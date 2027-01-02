use super::*;
/// The vanes face each other. Their unequal heights leave a deep notch
/// between the tips even when seen obliquely across the valley.
pub(super) fn aperture(q: &mut Quarter, r: f32, height: f32, yaw: f32) {
	for (turn, rise) in [(yaw, 1.), (yaw + PI, 0.68)] {
		for (skin, tint) in
			[(VaneSkin::Back, OXIDE), (VaneSkin::Lining, brass(0xc38345)), (VaneSkin::Fold, LIP)]
		{
			q.instance(
				Form::SunVane(skin),
				Vec3::ZERO,
				v(r, height * rise, r),
				Quat::from_rotation_y(turn),
				tint,
			);
		}
	}
}

use super::ascent::{flight, ring, sector};
const STOREY: f32 = 3.6;
impl SunCrown {
	pub(super) fn cap(self, q: &mut Quarter, r: f32) {
		match self {
			Self::Domes => shrine(q, r / 5.),
			Self::Vanes => {
				q.cone(v(0., 0.33, 0.), r, r * 1.1, 0.66, BLUE);
				q.cylinder(v(0., 0.69, 0.), r * 1.1, 0.09, LIP);
				q.section(Vec3::Y * 0.72, 0., |q| aperture(q, r, r * 2.5, 0.18));
			}
		}
	}
}
pub(super) fn build(q: &mut Quarter, crown: SunCrown, hash: SeededHash) {
	// The shoulder wraps behind the approach, with a notch on the
	// south side for the last steps. One clear ring around the oculus.
	for (y, r) in [(18., 20.), (21., 18.9), (23., 18.1)] {
		sector(q, y, 2., r, 72, 180., 274, ashlar(0xb58467));
	}
	ring(q, 23.73, 0.54, 13.6, 42, flagstone(0xe6bc89));
	sector(q, 23.8, 0.4, 19.7, 68, 180., 274, flagstone(IVORY));
	q.block(v(0., 23.69, 12.63), v(10.4, 0.62, 1.94), ashlar(IVORY));
	sector(q, 24.42, 0.84, 5.99, 96, 180., 287, BLUE);
	sector(q, 24.88, 0.09, 6.06, 94, 180., 287, LIP);
	sector(q, 24.91, 0.08, 19.55, 98, 180., 274, LIP);
	sector(q, 24.41, 0.82, 19.55, 98, 180., 274, ashlar(0xb47e5f));
	for s in [-1., 1.] {
		let yaw = -s * FRAC_PI_2;
		for (z, levels) in [(6., if s < 0. { 4 } else { 3 }), (-5., if s < 0. { 9 } else { 11 })] {
			q.section(v(10.5 * s, COURT, z), yaw, |q| {
				Tower { levels, crown, main: false }.build(q, hash)
			});
		}
	}
	q.section(v(0., COURT, -15.), 0., |q| Tower { levels: 15, crown, main: true }.build(q, hash));
	// Both galleries join real landings. The second crosses above
	// the open throat, with a view straight down to the suspended lens.
	for (z, level) in [(6., 1.), (-5., 3.)] {
		let y = COURT + level * STOREY;
		let rise = if level == 1. { 0.84 } else { 3.8 };
		let seat = v(0., y - 0.4 - rise, z);
		q.arc(seat, v(6.33, rise, 2.38), Quat::IDENTITY, 180, 83, vein(0xe3bf8c));
		for side in [-1., 1.] {
			q.arc(seat + v(0., 0., 1.21 * side), v(6.35, rise, 0.11), Quat::IDENTITY, 180, 95, LIP);
		}
		q.block(v(0., y - 0.21, z), v(13.94, 0.42, 2.5), vein(IVORY));
		for s in [-1., 1.] {
			q.block(v(0., y + 0.32, z + s * 1.16), v(13.48, 0.65, 0.19), BLUE);
			q.block(v(0., y + 0.69, z + s * 1.16), v(13.48, 0.09, 0.2), LIP);
			q.block(v(0., y - 0.36, z + s * 1.25), v(13.48, 0.17, 0.12), OXIDE);
		}
	}
	q.view("sun-court", v(0., 25.62, 11.96), v(0., 28.9, -9.), 1.3);
	q.view("sun-bridge", v(-4.8, 29.22, 6.), v(4.2, 28.66, 4.2), 1.45);
	q.view("sun-crown", v(0., 76.02, -12.17), v(0., 75.83, -16.6), 1.46);
	q.view("sun-high", v(0., 76.02, -11.5), v(0., 70., 5.), 1.22);
	q.view("sun-eye", v(6.1, 27.5, -1.), v(-2., 18.2, 0.), 1.46);
}
struct Tower {
	levels: u32,
	crown: SunCrown,
	main: bool,
}
impl Tower {
	fn build(&self, q: &mut Quarter, hash: SeededHash) {
		let dome = self.crown == SunCrown::Domes;
		let high = STOREY * self.levels as f32;
		let skin = ashlar(if dome { 0xbc8757 } else { 0xe1bb90 });
		let phase = (hash.unit(406 + self.levels) * 6.) as u32;
		for i in 0..self.levels {
			let y = i as f32 * STOREY;
			q.landings.push(Landing {
				at: q.origin + Vec3::Y * y,
				rotation: q.rotation,
				level: i as u8,
				levels: self.levels as u8,
				rise: STOREY,
				stairs: Stairs::Drum,
			});
			let last = i + 1 == self.levels;
			let gallery = i == 0 || (!self.main && i == if self.levels < 6 { 1 } else { 3 });
			let radius = 4.56 - 0.34 * y / high;
			let rim = if i % 3 == 2 { radius + 0.48 } else { radius + 0.1 };
			// The disk stops at the stair. Avoid a slab across the spiral.
			q.cylinder(v(0., y - 0.13, 0.), 1.94, 0.26, flagstone(0xe9c593));
			ring(q, y - 0.145, 0.29, rim, (358. / rim) as u8, skin);
			ring(q, y - 0.29, 0.11, rim + 0.03, 94, if dome { BLUE } else { OXIDE });
			if last {
				sector(q, y - 0.128, 0.256, 3.6, 53, 0., 60, flagstone(0xc89969));
				sector(q, y + 0.37, 0.74, 1.94, 92, 180., 300, OXIDE);
			} else {
				q.group(Detail::Circulation, |q| flight(q, y, false));
			}
			// On the older drums narrow ceramic archivolts frame the windows.
			// On the vane towers, pairs of folded blades span two floors.
			if dome {
				for j in 1..12 {
					q.section(Vec3::Y * y, j as f32 * TAU / 12., |q| {
						let at = v(0., 1.99, radius - 0.07);
						q.arc(at, v(0.88, 0.95, 0.21), Quat::IDENTITY, 180, 81, BLUE);
						for s in [-1., 1.] {
							q.block(at + v(s * 0.794, -0.54, 0.), v(0.153, 1.12, 0.21), BLUE);
						}
					});
				}
			} else if i % 2 == 0 && !last {
				for j in 0..6 {
					q.section(Vec3::Y * y, (j as f32 + 0.25) * TAU / 6., |q| {
						let d = if j % 2 == 0 { 0.68 } else { 0.39 };
						// Lift the fins above head height along the court walk.
						let lift =
							if i == 0 && !self.main && (j == 0 || j == 5) { 2.56 } else { 0. };
						q.batter(
							v(0., 3.56 + 0.5 * lift, radius + 0.16),
							v(0.46, 7.14 - lift, d + 0.39),
							0.52,
							OXIDE,
						);
						q.beam(
							v(0., 0.09 + lift, radius + d * 0.5 + 0.37),
							v(0., 7.09, radius + d * 0.26 + 0.29),
							0.059,
							LIP,
						);
					});
				}
			}
			for j in 0..12 {
				let gap = j == 0 && gallery;
				q.section(Vec3::Y * y, TAU * j as f32 / 12., |q| {
					let span = if gallery && (j == 0 || j == 11) {
						9
					} else if dome {
						9
					} else {
						14
					};
					if !gap {
						sector(
							q,
							0.44,
							0.88,
							radius,
							86,
							0.,
							30,
							if i % 3 == 2 { BLUE } else { skin },
						);
						sector(q, 0.902, 0.05, radius + 0.03, 89, 0., 30, LIP);
					}
					sector(q, 3.1, 0.72, radius, 85, 0., 30, skin);
					// A deep reveal faces a different patch of sky on each turn.
					sector(
						q,
						1.6,
						3.21,
						radius,
						86,
						15.,
						span,
						if !dome && (j + i) % 4 == 0 { OXIDE } else { skin },
					);
					if j % 2 == 0 {
						q.group(Detail::Facade, |q| {
							let a = PI / 12.;
							q.rot(
								v(radius * a.sin(), 1.8, radius * a.cos()),
								v(0.08, 2.88, 0.13),
								Quat::from_rotation_y(a),
								if dome { LIP } else { OXIDE },
							);
						});
					}
				});
			}
			q.group(Detail::Fittings, |q| {
				q.section(Vec3::Y * y, 0., |q| {
					let tint = if i % 2 == 0 { cloth(0x944431) } else { cloth(0x1b5c66) };
					q.cylinder(v(0., 0.016, 0.), 1.67, 0.032, tint);
					match (phase + i) % 4 {
						0 if !last => {
							q.block(v(0., 0.25, -0.86), v(2.32, 0.5, 1.32), wood(0x60352e));
							q.block(v(0., 0.55, -0.86), v(2.3, 0.15, 1.31), cloth(IVORY));
							q.block(v(0.44, 0.64, -0.86), v(1.26, 0.08, 1.33), tint);
						}
						1 if !last => {
							for s in [-1., 1.] {
								q.block(v(1.25 * s, 0.24, 0.), v(0.63, 0.48, 2.12), wood(0x562f27));
								q.block(
									v(1.25 * s, 0.55, 0.),
									v(0.68, 0.14, 2.17),
									cloth(0xd6884c),
								);
							}
						}
						_ => {
							q.cylinder(v(0., 0.45, -0.62), 0.46, 0.84, OXIDE);
							q.cylinder(v(0., 0.9, -0.62), 0.94, 0.12, LIP);
							if last {
								q.ball(v(0., 1.32, -0.62), Vec3::splat(0.34), glow(0xffc477));
								for t in [0.23, 0.97] {
									q.torus(
										v(0., 1.32, -0.62),
										0.65 + t * 0.17,
										0.023,
										Quat::from_rotation_x(t),
										LIP,
									);
								}
							} else {
								q.block(v(0., 0.97, -0.62), v(1.46, 0.02, 0.76), cloth(0xf5df9f));
								for k in -2..=2 {
									q.block(
										v(0., 0.99, -0.62 + k as f32 * 0.11),
										v(1.05, 0.012, 0.026),
										wood(INK),
									);
								}
							}
						}
					}
				})
			});
		}
		q.section(Vec3::Y * high, 0., |q| {
			if dome || self.levels < 6 {
				self.crown.cap(q, 4.24);
			} else {
				let r = if self.main { 6.6 } else { 4.87 };
				q.cylinder(Vec3::Y * 0.22, 4.41, 0.48, BLUE);
				for k in 0..12 {
					let a = TAU * (k as f32 + 0.5) / 12.;
					q.section(Vec3::ZERO, a, |q| {
						q.batter(v(0., 2.06, 3.63), v(0.91, 3.36, 0.84), 0.52, vein(IVORY));
						q.beam(v(0., 1.56, 3.93), v(0., 4.45, r * 0.89), 0.17, LIP);
					});
				}
				q.cone(Vec3::Y * 4.28, 4.26, r, 1.06, OXIDE);
				q.cylinder(Vec3::Y * 4.84, r, 0.11, LIP);
				q.section(Vec3::Y * 4.89, 0., |q| {
					aperture(q, r, if self.main { 18.6 } else { 9.4 }, 0.18)
				});
			}
		});
	}
}

/// One climbable drum for reuse outside the precinct. The door faces +Z.
pub(super) fn lone(q: &mut Quarter, levels: u32, crown: SunCrown, main: bool, hash: SeededHash) {
	Tower { levels, crown, main }.build(q, hash);
}
