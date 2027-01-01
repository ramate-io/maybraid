//! Work on the street, quieter rooms above, and a shared room at the crown.
//! Leave both ends of the screen open so a visitor can loop around a bench
//! or reach a bed without crossing the stair.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Use {
	Studio,
	Apartment,
	Weave,
	Bales,
	Dyes,
	Chart,
	Kitchen,
	Infirmary,
	Nursery,
	Pattern,
	Guest,
	Tea,
	Observatory,
	Bells,
	Winch,
	Dispatch,
}
use Use::*;

pub(super) fn purpose(t: Tower, level: u8) -> Use {
	let top = level + 1 == t.levels;
	let i = t.trade as usize;
	match (t.kind, level) {
		(Kind::Fan, _) if top => Observatory,
		(Kind::Fan, 0) => [Tea, Chart, Kitchen][i % 3],
		(Kind::Fan, _) => [Chart, Guest, Tea, Kitchen, Nursery][(i + level as usize) % 5],
		(Kind::Pylon, 0) => Dispatch,
		(Kind::Pylon, _) if top => Observatory,
		(Kind::Pylon, _) => [Winch, Bells, Dispatch, Chart][(i + level as usize) % 4],
		(Kind::Studio, 1) => Studio,
		(Kind::Home, 1) => Apartment,
		(Kind::Weaver, 0) => Weave,
		(Kind::Weaver, 1) => Bales,
		(Kind::Weaver, 2) => Dyes,
		(Kind::Studio, 0) => Chart,
		(Kind::Home, 0) => Kitchen,
		(Kind::House | Kind::Fold, 0) => {
			[Tea, Dyes, Pattern, Kitchen, Infirmary, Weave, Chart][i % 7]
		}
		(Kind::Studio, _) if top => Observatory,
		(Kind::Home, _) if top => Nursery,
		(Kind::Weaver, _) if top => Pattern,
		(_, _) if top => [Tea, Nursery, Observatory][i % 3],
		(Kind::Home, 2) => Guest,
		(Kind::Studio, 2) => Pattern,
		_ => {
			let sequence = match t.kind {
				Kind::Home | Kind::Fold => [Guest, Kitchen, Guest, Infirmary, Tea, Nursery],
				Kind::Weaver => [Weave, Pattern, Guest, Kitchen, Chart, Bales],
				_ => [Infirmary, Chart, Pattern, Guest, Kitchen, Dyes],
			};
			sequence[(i + level as usize) % sequence.len()]
		}
	}
}

pub(super) fn views(q: &mut Quarter, t: Tower) {
	let top = (t.levels - 1) as f32 * STOREY;
	let first_fold = !q.views.iter().any(|v| v.name == "loom-fold");
	let mut shot = |name, y, eye: Vec3, target: Vec3, fov| {
		q.view(name, eye + Vec3::Y * y, target + Vec3::Y * y, fov)
	};
	match t.kind {
		Kind::Weaver => {
			shot("loom-workshop", 0., vec3(3.84, 1.69, 4.16), vec3(6.56, 1.36, -0.8), 1.13);
			shot("loom-stair", 0., vec3(-5.52, 1.6, 0.26), vec3(-1.42, 1.9, -3.46), 1.17);
			shot("loom-store", STOREY, vec3(4.18, 1.56, 4.15), vec3(6.53, 1.32, -1.64), 1.09);
			shot("loom-dyes", 2. * STOREY, vec3(4.01, 1.92, 3.47), vec3(6.45, 1.04, -0.74), 1.12);
			shot("loom-pattern", top, vec3(7.94, 1.61, 3.32), vec3(6.27, 1.22, -0.54), 1.17);
		}
		Kind::Home => {
			shot("loom-guest", 2. * STOREY, vec3(4., 1.6, 4.37), vec3(6.72, 1.34, -1.48), 1.11);
			shot("loom-nursery", top, vec3(3.94, 1.54, 4.22), vec3(6.36, 1.34, -1.42), 1.15);
			shot("loom-kitchen", 0., vec3(3.86, 1.62, 4.13), vec3(6.41, 1.14, -1.42), 1.19);
		}
		Kind::Studio => {
			shot("loom-chart", 0., vec3(3.92, 1.61, 3.68), vec3(6.35, 1.31, -0.58), 1.22);
			shot(
				"loom-gallery",
				3. * STOREY,
				vec3(-6.05, 1.52, 4.64),
				vec3(-7.18, 1.93, -1.56),
				1.13,
			);
			shot("loom-crown", top, vec3(3.91, 1.64, 3.86), vec3(6.17, 1.52, -0.45), 1.07);
		}
		Kind::Pylon if t.trade == 0 => {
			shot("loom-gatehouse", 0., vec3(2.67, 1.63, 0.84), vec3(-0.4, 1.54, -5.07), 1.26);
			shot("loom-bells", STOREY, vec3(1.86, 1.56, -1.89), vec3(-0.04, 1.47, -6.63), 1.2);
		}
		Kind::Pylon => {
			shot("loom-beacon", top, vec3(-1.32, 1.67, -3.63), vec3(0.31, 1.44, -6.81), 1.17);
			shot(
				"loom-drive",
				3. * STOREY,
				vec3(1.92, 1.52, -2.04),
				vec3(-0.31, 1.44, -6.75),
				1.15,
			);
		}
		Kind::Fold if first_fold => {
			q.view("loom-fold", vec3(-6.86, top + 1.6, 3.96), vec3(1.86, top + 1.34, 0.14), 1.21);
		}
		_ => {}
	}
}

pub(super) fn fit(q: &mut Quarter, t: Tower, level: u8, boulevard: bool) {
	let role = purpose(t, level);
	let dye = [INDIGO, JADE, MADDER, t.dye][(t.trade as usize + level as usize) % 4];
	if matches!(role, Studio | Apartment) {
		// The balcony suites keep their original fittings and open return.
		suite(q, role == Studio, if boulevard { collection::tower } else { gate });
		return;
	}
	if t.kind == Kind::Fan {
		// A narrow stair gallery opens into a single room in each wind tower.
		q.section(vec3(2.26, 0., -0.3), 0., |q| {
			q.light(vec3(0., 2.72, 0.), 0xffd897, 5700., 6.);
			q.block(vec3(-3., 1.71, -1.05), vec3(0.19, 3.42, 3.46), cast(dye));
			q.block(vec3(-2.89, 1.73, 0.63), vec3(0.04, 3.43, 0.06), brass(GILT));
			q.group(Detail::Fittings, |q| {
				pendant(q, vec3(0., 2.76, 1.6), dye);
				hanging(q, vec3(0., 1.9, -4.85), 0., dye);
				match role {
					Guest => beds(q, dye, false),
					Nursery => q.section(Vec3::Z * 0.45, 0., garden),
					_ => worktable(q, role, dye),
				}
			});
		});
		return;
	}
	if t.kind == Kind::Pylon {
		signal(q, role, dye);
		return;
	}
	let turn = t.deck() == CourtDeck::Return;
	if turn {
		// The left bay receives visitors between the stair and the window.
		q.block(vec3(-8.34, 0.24, 0.4), vec3(1.27, 0.48, 4.34), wood(TEAK));
		q.block(vec3(-8.34, 0.55, 0.4), vec3(1.29, 0.14, 4.38), linen(dye));
		hanging(q, vec3(-9.47, 1.92, -0.36), FRAC_PI_2, dye);
	} else {
		// A reading nook looks into the work bay through a staggered screen.
		q.block(vec3(2.96, 1.72, -0.83), vec3(0.19, 3.44, 4.26), cast(dye));
		for z in [-2.98, 1.33] {
			q.block(vec3(2.96, 1.75, z), vec3(0.24, 3.5, 0.11), brass(GILT));
		}
		q.group(Detail::Fittings, |q| {
			low_seat(q, -1.88, -2.53, 0., 3, dye);
			q.block(vec3(-1.8, 0.022, -1.16), vec3(4.6, 0.04, 3.84), linen(0xb58661));
			q.cylinder(vec3(-1.8, 0.24, -0.71), 0.57, 0.44, alloy(SHADE));
			q.cylinder(vec3(-1.8, 0.5, -0.71), 0.82, 0.09, marble(BONE));
			q.cone(vec3(-1.8, 0.68, -0.71), 0.17, 0.08, 0.29, glaze(JADE));
			hanging(q, vec3(-1.88, 1.91, -5.26), 0., dye);
		});
	}
	q.section(Vec3::X * 6.2, 0., |q| {
		q.light(vec3(0., 2.71, 1.36), 0xffdfa0, 9600., 8.);
		// Run the pendant beam into a pair of ceiling rails. Keep a
		// small gap between the wood and the glowing return strips.
		for x in [-2.66, 2.66] {
			q.block(vec3(x, 3.48, 0.), vec3(0.22, 0.16, 10.86), wood(TEAK));
			q.block(vec3(x, 3.37, 0.), vec3(0.063, 0.045, 7.66), glow(0xffd494));
		}
		q.block(Vec3::Y * 3.43, vec3(6.16, 0.17, 0.23), wood(TEAK));
		if level > 0 && t.deck() != CourtDeck::Fold {
			q.block(vec3(3.37, 1.1, 0.), vec3(0.44, 0.096, 10.77), wood(TEAK));
			q.block(vec3(3.12, 1.08, 0.), vec3(0.056, 0.055, 10.72), brass(BRASS));
		}
		q.group(Detail::Fittings, |q| {
			if role == Weave {
				hall::work_lights(q, INDIGO);
			} else {
				let offset = if matches!(role, Guest | Infirmary) { 1.42 } else { 0. };
				if offset > 0. {
					q.block(vec3(0., 3.42, offset), vec3(5.42, 0.17, 0.18), wood(TEAK));
				}
				pendant(q, vec3(0., 2.78, offset), dye);
			}
			if !matches!(role, Guest | Infirmary | Weave) {
				q.block(vec3(0., 0.013, 0.), vec3(5.68, 0.024, 4.37), linen(dye));
				for sign in [-1., 1.] {
					q.block(vec3(sign * 2.69, 0.031, 0.), vec3(0.047, 0.012, 4.28), brass(GILT));
				}
			}
			match role {
				Weave => {
					textiles::rack(q, MADDER);
					textiles::loom(q, JADE, BONE);
				}
				Bales => {
					textiles::rack(q, INDIGO);
					for x in [-1.3, 1.3] {
						q.block(vec3(x, 0.53, 0.), vec3(1.8, 1.06, 1.6), linen(INDIGO));
						q.block(vec3(x, 0.53, 0.), vec3(0.14, 1.09, 1.64), brass(GILT));
					}
				}
				Guest | Infirmary => beds(q, dye, role == Infirmary),
				Nursery => garden(q),
				Dyes => vats(q),
				_ => worktable(q, role, dye),
			}
		});
	});
}

fn pendant(q: &mut Quarter, p: Vec3, dye: u32) {
	for side in [-1., 1.] {
		let r = Vec3::X * side * 0.82;
		q.beam(p + r, p + r + Vec3::Y * 0.73, 0.024, brass(GILT));
	}
	q.torus(p, 0.82, 0.062, Quat::IDENTITY, brass(BRASS));
	q.torus(p - Vec3::Y * 0.06, 0.76, 0.026, Quat::IDENTITY, glow(0xffdb97));
	q.cylinder(p + Vec3::Y * 0.07, 0.74, 0.11, glaze(dye));
}

fn hanging(q: &mut Quarter, at: Vec3, turn: f32, dye: u32) {
	q.section(at, turn, |q| {
		q.block(Vec3::ZERO, vec3(3.12, 2.46, 0.09), wood(TEAK));
		for x in [-1.27, 1.27] {
			q.beam(vec3(x, 1.21, 0.), vec3(x, 1.68, 0.), 0.044, brass(GILT));
		}
		q.block(Vec3::Z * 0.06, vec3(2.96, 2.29, 0.053), linen(dye));
		for i in -2..=2 {
			let p = vec3(i as f32 * 0.54, 0., 0.1);
			let tilt = Quat::from_rotation_z(PI * 0.25);
			let w = if i == 0 { 0.54 } else { 0.32 };
			q.rot(p, vec3(w, w, 0.03), tilt, brass(GILT));
			q.rot(
				p + Vec3::Z * 0.021,
				vec3(w * 0.71, w * 0.71, 0.018),
				tilt,
				linen(if i == 0 { GUAVA } else { JADE }),
			);
		}
	});
}

fn worktable(q: &mut Quarter, role: Use, dye: u32) {
	furniture::table(q);
	if role != Observatory {
		furniture::benches(q);
	}
	if role == Pattern {
		textiles::rack(q, dye);
		for sign in [-1., 1.] {
			q.beam(
				vec3(sign * 1.45, 0.93, -0.56),
				vec3(sign * 1.45, 2.54, -0.56),
				0.057,
				wood(TEAK),
			);
		}
		q.block(vec3(0., 2.51, -0.56), vec3(3.02, 0.067, 0.061), brass(GILT));
		for i in -3..=3 {
			let x = i as f32 * 0.43;
			let h = 0.42 + 0.13 * (x * 4.).cos();
			q.cylinder(
				vec3(x, 0.94 + h * 0.5, 0.),
				0.14,
				h,
				linen([PAPAYA, BONE, MADDER, JADE][(i + 3) as usize % 4]),
			);
			q.cylinder(vec3(x, 0.95 + h, 0.), 0.17, 0.044, brass(BRASS));
			let tip = vec3(x, 1. + h, 0.);
			let eye = vec3(x * 0.43, 2.42, -0.56);
			q.beam(tip, eye, 0.018, linen(if i % 2 == 0 { PAPAYA } else { BONE }));
			q.beam(
				eye,
				vec3(-x, 1.12, -0.68),
				0.015,
				linen(if i % 2 == 0 { JADE } else { MADDER }),
			);
			q.torus(eye, 0.068, 0.012, Quat::from_rotation_x(FRAC_PI_2), brass(GILT));
		}
		return;
	}
	hanging(q, vec3(0., 1.93, -4.99), 0., dye);
	match role {
		Chart => furniture::scrolls(q),
		Kitchen | Tea => {
			furniture::meal(q);
			if role == Kitchen {
				for i in -2..=2 {
					let x = i as f32 * 0.87;
					q.cylinder(vec3(x, 2.88, -4.21), 0.024, 1.16, brass(GILT));
					q.torus(
						vec3(x, 2.14, -4.21),
						0.29,
						0.034,
						Quat::from_rotation_x(FRAC_PI_2),
						brass(BRASS),
					);
					q.instance(
						Form::Frustum(910),
						vec3(x, 2.14, -4.21),
						vec3(0.26, 0.083, 0.26),
						Quat::from_rotation_x(FRAC_PI_2),
						alloy(0xb1653e),
					);
				}
				q.block(vec3(0., 3.42, -4.21), vec3(5.44, 0.18, 0.14), wood(TEAK));
			}
			q.block(vec3(0., 0.47, -4.51), vec3(5.12, 0.94, 0.89), wood(TEAK));
			q.block(vec3(0., 0.98, -4.51), vec3(5.21, 0.09, 0.96), marble(BONE));
			for k in -2..=2 {
				let h = if role == Tea { 0.32 } else { 0.57 };
				let p = vec3(0.8 * k as f32, 1.03, -4.37);
				q.cone(
					p + Vec3::Y * h * 0.5,
					0.18,
					0.25,
					h,
					glaze(if k % 2 == 0 { JADE } else { MADDER }),
				);
				q.cylinder(p + Vec3::Y * h, 0.27, 0.064, brass(BRASS));
			}
		}
		Observatory => orrery(q),
		_ => {}
	}
}

fn orrery(q: &mut Quarter) {
	let p = Vec3::Y * 1.7;
	q.cylinder(Vec3::Y * 1.03, 0.54, 0.18, alloy(SHADE));
	q.beam(Vec3::Y * 1.1, p, 0.061, brass(GILT));
	q.ball(p, Vec3::splat(0.165), glow(0xffc46e));
	for i in 0..3 {
		let r = 0.42 + 0.17 * i as f32;
		let tilt = Quat::from_rotation_z(i as f32 * 1.07) * Quat::from_rotation_x(1.17);
		q.torus(p, r, 0.026, tilt, brass(GILT));
		q.ball(p + tilt * Vec3::X * r, Vec3::splat(0.084), glaze([JADE, MADDER, BONE][i]));
	}
}

fn beds(q: &mut Quarter, dye: u32, clinic: bool) {
	for side in [-1., 1.] {
		let x = side * 1.56;
		q.block(vec3(x, 0.23, -0.72), vec3(1.85, 0.46, 2.95), wood(TEAK));
		pad(q, vec3(x, 0.57, -0.72), vec3(1.85, 0.24, 2.96), Quat::IDENTITY, linen(BONE));
		pad(q, vec3(x, 0.77, -1.76), vec3(1.24, 0.21, 0.55), Quat::IDENTITY, linen(CHALK));
		q.block(
			vec3(x, 0.73, -0.21),
			vec3(1.86, 0.09, 1.95),
			linen(if clinic { JADE } else { dye }),
		);
		q.block(vec3(x, 0.784, 0.54), vec3(1.87, 0.02, 0.06), brass(GILT));
		q.block(
			vec3(x, 1.06, -2.34),
			vec3(2.16, 2.12, 0.18),
			cast(if clinic { LIME } else { GUAVA }),
		);
	}
	q.block(
		vec3(0., 1.71, -1.3),
		vec3(0.09, 3.42, 3.15),
		linen(if clinic { BONE } else { PAPAYA }),
	);
	if clinic {
		q.block(vec3(0., 0.47, -4.8), vec3(5., 0.94, 0.91), marble(BONE));
		for k in -3..=3 {
			let x = k as f32 * 0.58;
			q.cylinder(vec3(x, 1.17, -4.76), 0.135, 0.46, glaze(JADE));
			q.cylinder(vec3(x, 1.48, -4.76), 0.085, 0.16, brass(GILT));
		}
	} else {
		textiles::rack(q, dye);
	}
}

fn garden(q: &mut Quarter) {
	for k in -1..=1 {
		let p = vec3(k as f32 * 1.71, 0., if k == 0 { -1.24 } else { 0. });
		q.cone(p + Vec3::Y * 0.37, 0.41, 0.67, 0.74, glaze(JADE));
		q.cylinder(p + Vec3::Y * 0.75, 0.7, 0.08, brass(GILT));
		q.cylinder(p + Vec3::Y * 0.79, 0.62, 0.034, matte(0x584134));
		fronds(q, p + Vec3::Y * 0.79, if k == 0 { 1.85 } else { 1.33 });
	}
	q.block(vec3(0., 0.29, -4.92), vec3(5.24, 0.58, 1.16), basalt(INK));
	q.block(vec3(0., 0.6, -4.92), vec3(4.98, 0.04, 1.), Finish::Pool.tint(JADE));
}

fn vats(q: &mut Quarter) {
	for i in -1..=1 {
		let p = vec3(i as f32 * 1.74, 0., (i * i) as f32 * 0.89 - 0.88);
		q.cone(p + Vec3::Y * 0.48, 0.55, 0.77, 0.96, glaze(SHADE));
		q.cylinder(p + Vec3::Y * 0.96, 0.78, 0.095, brass(BRASS));
		q.cylinder(
			p + Vec3::Y * 1.02,
			0.69,
			0.044,
			glaze([0xb83136, 0x009f83, 0x3948ae][(i + 1) as usize]),
		);
		for (y, r) in [(0.14, 0.59), (0.73, 0.72)] {
			q.torus(p + Vec3::Y * y, r, 0.044, Quat::IDENTITY, alloy(0xb96338));
		}
		for side in [-1., 1.] {
			q.torus(
				p + vec3(side * 0.72, 0.71, 0.),
				0.118,
				0.032,
				Quat::from_rotation_x(FRAC_PI_2),
				brass(BRASS),
			);
		}
		let tip = p + vec3(0.59, 2., 0.14);
		q.beam(p + Vec3::Y, tip, 0.067, wood(TEAK));
		q.ball(tip, Vec3::splat(0.083), brass(GILT));
	}
	textiles::rack(q, MADDER);
}

fn signal(q: &mut Quarter, role: Use, dye: u32) {
	q.light(vec3(0., 2.72, -4.32), 0xffd99e, 8600., 8.);
	q.light(vec3(0., 2.53, 4.81), 0x98dbe0, 5600., 6.7);
	q.block(vec3(0., 0.02, -5.98), vec3(4.9, 0.04, 3.53), linen(dye));
	q.group(Detail::Fittings, |q| {
		q.section(vec3(0., 0., -6.43), 0., |q| match role {
			Bells => {
				q.block(Vec3::Y * 3.42, vec3(5.5, 0.2, 0.25), wood(TEAK));
				for i in -3..=3 {
					let x = i as f32 * 0.73;
					let length = 1.48 + 0.52 * (x * 1.42).cos();
					q.block(vec3(x, 0.28, 0.19), vec3(0.57, 0.56, 0.83), cast(SHADE));
					q.rot(
						vec3(x, 0.59, 0.19),
						vec3(0.53, 0.068, 0.72),
						Quat::from_rotation_x(0.18),
						brass(GILT),
					);
					q.torus(vec3(x, 3.42 - length, 0.), 0.21, 0.041, Quat::IDENTITY, brass(BRASS));
					q.cylinder(vec3(x, 3.29 - length * 0.5, 0.), 0.119, length, brass(GILT));
					q.cone(vec3(x, 3.29 - length, 0.), 0.27, 0.12, 0.41, alloy(0xba6234));
					q.ball(vec3(x, 3.06 - length, 0.), Vec3::splat(0.087), glow(0xffb054));
				}
			}
			Winch => {
				for side in [-1., 1.] {
					q.block(vec3(side * 1.54, 1.71, 0.), vec3(0.33, 3.42, 0.59), cast(JADE));
				}
				let p = Vec3::Y * 1.69;
				q.beam(p - Vec3::X * 1.6, p + Vec3::X * 1.6, 0.24, alloy(INK));
				q.torus(p, 1.3, 0.14, Quat::from_rotation_x(FRAC_PI_2), alloy(0xb45533));
				for side in [-1., 1.] {
					q.beam(
						p + Vec3::X * side * 1.26,
						vec3(side * 1.23, 3.54, 0.),
						0.065,
						wood(TEAK),
					);
				}
				q.torus(
					p + Vec3::Z * 0.09,
					0.32,
					0.07,
					Quat::from_rotation_x(FRAC_PI_2),
					brass(GILT),
				);
				for k in 0..21 {
					let r = Quat::from_rotation_z(TAU * k as f32 / 21.);
					q.rot(p + r * vec3(0., 1.32, 0.12), vec3(0.062, 0.22, 0.082), r, brass(BRASS));
				}
				for j in 0..7 {
					q.beam(
						p,
						p + Quat::from_rotation_z(TAU * j as f32 / 7.) * Vec3::Y * 1.3,
						0.07,
						brass(GILT),
					);
				}
			}
			_ => {
				furniture::table(q);
				if role == Observatory {
					orrery(q);
				} else {
					furniture::scrolls(q);
				}
			}
		});
		q.section(vec3(0., 0., 6.51), PI, |q| {
			low_seat(q, 0., -0.34, 0., 3, dye);
			hanging(q, vec3(0., 1.96, -1.51), 0., INDIGO);
		});
	});
}
