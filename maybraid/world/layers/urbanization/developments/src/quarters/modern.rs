//! Palm Court. The tramway forks around a settling pool below a woven
//! rain collector. The two houses by the junction have fitted suites.
mod collection;
mod housing;
pub(super) mod loom;
pub mod profile;

const LIME: u32 = 0xd5bf9d;
const CHALK: u32 = 0xffedcb;
const OCEAN: u32 = 0x357373;
const SHADE: u32 = 0x214353;
const TEAK: u32 = 0x99532e;
const BRASS: u32 = 0xd8a654;
const GUAVA: u32 = 0x983c42;
const LAGOON: u32 = 0x577778;
const INK: u32 = 0x27263f;
const PAPAYA: u32 = 0xc99558;
const FERN: u32 = 0x24744b;
const STOREY: f32 = 3.8;

use super::*;

fn cast(tint: u32) -> u32 {
	Finish::Cast.tint(tint)
}
fn glass(tint: u32) -> u32 {
	Finish::Frit.tint(tint)
}
fn linen(tint: u32) -> u32 {
	Finish::Linen.tint(tint)
}

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let h = SeededHash::new(seed);
	q.block(vec3(0., -3., 0.), vec3(166., 6., 166.), flagstone(0xd6bb91));
	collection::boulevard(q);
	for (i, (x, z, floors, hue)) in [
		(-26., 4., 7, 0x215361),
		(26., 4., 5, 0x953848),
		(-29., 39., 5, 0x345563),
		(32., 52., 7, 0xa8523b),
	]
	.into_iter()
	.enumerate()
	{
		let office = (i < 2).then_some(x < 0.);
		let phase = TAU * h.unit(136 + i as u32);
		q.section(vec3(x, 0., z), 0., |q| {
			housing::CourtHouse { floors, accent: hue, office, phase }.build(q);
		});
	}
	for side in [-1., 1.] {
		q.section(vec3(side * 35., 0., -39.), 0., |q| {
			housing::fan(q, side, if side < 0. { 11 } else { 8 })
		});
		for (i, z) in [-58., -34., -1., 26., 56.].into_iter().enumerate() {
			let floors =
				6 + (h.unit(802 + i as u32 + if side < 0. { 10 } else { 0 }) * 7.) as usize;
			q.section(vec3(side * 64., 0., z), -side * FRAC_PI_2, |q| {
				housing::tenement(q, floors, if i % 2 == 0 { 0x958578 } else { 0xc4b6a1 });
			});
		}
	}
	for (x, floors) in [(-45., 7), (-16., 9), (14., 6), (44., 8)] {
		q.section(vec3(x, 0., -73.), 0., |q| housing::tenement(q, floors, 0xd4c1a8));
	}

	q.view("avenue", vec3(-4.3, 2.2, 20.5), vec3(0., 21.5, -41.), 1.115);
	q.view("fan", vec3(-9., 6., -5.), vec3(-31., 21., -38.), 1.21);
	q.view("boulevard", vec3(3.4, 3., 23.), vec3(1., 22., -43.), 1.095);
	q.view("skyline", vec3(41., 86., 115.), vec3(0., 21., -11.), 0.90);
	q.view("city", vec3(14., 39., 39.), vec3(0., 24., -25.), 1.025);
	q.view("rill", vec3(5.95, 1.64, -12.1), vec3(-2., 3.25, -22.), 1.01);
	q.view("porch", vec3(8.1, 1.64, 14.6), vec3(19., 6.3, 0.), 1.12);
	q.view("pool", vec3(0.3, 2.23, -9.), vec3(0., 7., -38.), 1.09);
	q.view("fins", vec3(1.6, 9., -14.), vec3(25., 12., 4.), 1.03);
	q.view("loom", vec3(20., 52., -6.), vec3(0., 43., -44.), 0.94);
	q.view("turnout", vec3(14., 4., -22.9), vec3(-22., 6., -6.), 1.08);
	q.view("arcade", vec3(-7.6, 1.65, -31.), vec3(5., 3.8, -39.), 1.12);
	q.view("veranda", vec3(11.45, 6.3, 5.), vec3(14., 5.1, 0.), 1.13);
	for (name, x) in [("office", -26.), ("apartment", 26.)] {
		q.view(name, vec3(x + 3.9, STOREY + 1.58, 8.2), vec3(x - 0.65, STOREY + 1.28, 3.), 1.03);
	}
	q.view("atelier", vec3(-26.7, 5.24, 8.), vec3(-26., 5., 4.), 1.03);
}

// A 2 m gallery left of the bookcase connects the stair to either suite.
fn suite(q: &mut Quarter, office: bool, model: fn(&mut Quarter, f32)) {
	for k in 0..28 {
		q.block(
			vec3(1.69, 0.012, k as f32 * 0.406 - 5.48),
			vec3(17.23, 0.024, 0.4),
			wood([0xb47446, 0xbc8250, 0xcf915a][k % 3]),
		);
	}
	q.block(vec3(1.12, 1.75, -3.65), vec3(11.9, 3.5, 0.2), if office { OCEAN } else { 0xe1c990 });
	q.block(vec3(1.12, 0.1, -3.52), vec3(11.9, 0.2, 0.09), wood(TEAK));
	q.block(vec3(1.12, 3.32, -3.5), vec3(11.9, 0.24, 0.12), wood(TEAK));
	q.group(Detail::Fittings, |q| {
		// A shelving wall with alternating books, art vessels and paper files.
		q.section(vec3(-3.12, 0., -3.23), 0., |q| {
			q.block(vec3(0., 1.63, -0.24), vec3(3.35, 3.26, 0.1), wood(0x5b3323));
			for x in [-1.64, 0., 1.64] {
				q.block(vec3(x, 1.63, 0.), vec3(0.09, 3.26, 0.56), wood(TEAK));
			}
			for k in 0..=5 {
				let y = 0.27 + k as f32 * 0.57;
				q.block(vec3(0., y, 0.), vec3(3.34, 0.075, 0.6), wood(0xd49457));
				if k == 5 {
					continue;
				}
				for side in [-1., 1.] {
					if (k % 2 == 0) == (side < 0.) {
						for j in 0..8 {
							let h = 0.26 + 0.047 * ((j + k) % 4) as f32;
							let x = side * (0.16 + j as f32 * 0.136);
							let tint = [BRASS, GUAVA, LIME, OCEAN, INK][(j + k) % 5];
							q.block(vec3(x, y + 0.04 + h * 0.5, 0.05), vec3(0.128, h, 0.38), tint);
							q.block(vec3(x, y + 0.15, 0.247), vec3(0.094, 0.028, 0.018), LIME);
						}
					} else if office {
						for j in 0..2 {
							q.block(
								vec3(side * 0.79, y + 0.13 + j as f32 * 0.18, 0.),
								vec3(1.05, 0.17, 0.41),
								if j == 0 { LIME } else { 0xbe8753 },
							);
							q.block(
								vec3(side * 0.79, y + 0.13 + j as f32 * 0.18, 0.22),
								vec3(0.25, 0.055, 0.025),
								INK,
							);
						}
					} else {
						for j in 0..2 {
							let p = vec3(side * (0.56 + 0.51 * j as f32), y + 0.04, 0.02);
							let hue = if j == 0 { OCEAN } else { GUAVA };
							q.ball(p + Vec3::Y * 0.16, vec3(0.21, 0.18, 0.21), hue);
							q.cylinder(p + Vec3::Y * 0.33, 0.088, 0.16, hue);
						}
					}
				}
			}
		});
	});
	// Slatted privacy screen, open return beside it.
	for k in 0..12 {
		q.rot(
			vec3(5.45, 1.76, -3.3 + k as f32 * 0.3),
			vec3(0.29, 3.48, 0.1),
			Quat::from_rotation_y(-0.28),
			wood(TEAK),
		);
	}
	for (x, z, s) in [(-4.9, 0.45, 1.1), (3.91, -2.77, 1.18), (5., 3.1, 0.85)] {
		fern(q, vec3(x, 0.03, z), s);
	}
	// Suspended rings share a brass spine and a concealed light source.
	for (x, drop, r) in [(-2.61, 0.86, 0.32), (0.63, 1.18, 0.61), (3.47, 0.77, 0.29)] {
		let p = vec3(x, 3.35 - drop, -0.6);
		q.cylinder(p + Vec3::Y * (0.5 * drop), 0.013, drop, alloy(INK));
		q.cone(p + Vec3::Y * 0.095, 0.085, 0.042, 0.31, brass(BRASS));
		q.torus(p, r, 0.048, Quat::IDENTITY, brass(BRASS));
		q.torus(p - Vec3::Y * 0.037, r - 0.019, 0.026, Quat::IDENTITY, glow(0xffdc98));
		for i in 0..6 {
			let a = TAU * i as f32 / 6.;
			q.beam(p + Vec3::Y * 0.16, p + vec3(r * a.sin(), 0., r * a.cos()), 0.017, brass(BRASS));
		}
		q.light(p - Vec3::Y * 0.29, 0xffd5a0, 4800., 6.5);
	}
	for i in 0..15 {
		q.block(vec3(-5.4 + 0.76 * i as f32, 3.30, -0.4), vec3(0.084, 0.13, 6.5), wood(0x533323));
	}
	q.block(vec3(0., 3.29, -3.34), vec3(10., 0.042, 0.05), glow(0xffd192));
	q.group(Detail::Fittings, |q| if office { studio(q, model) } else { living(q) });
}

fn fern(q: &mut Quarter, p: Vec3, s: f32) {
	q.cone(p + Vec3::Y * (0.27 * s), 0.24 * s, 0.36 * s, 0.54 * s, tile(0xe77c43));
	q.cylinder(p + Vec3::Y * (0.55 * s), 0.38 * s, 0.08 * s, LIME);
	fronds(q, p + Vec3::Y * (0.55 * s), s);
}

fn fronds(q: &mut Quarter, root: Vec3, s: f32) {
	for i in 0..12 {
		let a = i as f32 * 2.4;
		let tip = root + vec3(a.cos() * 0.62, 0.55 + 0.27 * (i % 5) as f32, a.sin() * 0.62) * s;
		q.beam(root, tip, 0.038 * s, FERN);
		q.foliage(
			root.lerp(tip, 0.77),
			vec3(0.105, 0.38, 0.057) * s,
			Quat::from_rotation_arc(Vec3::Y, (tip - root).normalize()),
			[0x428451, 0x71803b, 0x206243][i % 3],
		);
	}
}

fn pad(q: &mut Quarter, p: Vec3, size: Vec3, turn: Quat, finish: u32) {
	q.instance(Form::Palm(PalmSkin::Cushion), p, size, turn, finish);
}

fn low_seat(q: &mut Quarter, x: f32, z: f32, yaw: f32, n: usize, accent: u32) {
	q.section(vec3(x, 0.03, z), yaw, |q| {
		let w = n as f32 + 0.17;
		for x in [-1., 1.] {
			let p = vec3(x * w * 0.35, 0.136, 0.);
			q.arc(
				p,
				vec3(0.3, 0.093, 0.06),
				Quat::from_rotation_y(FRAC_PI_2),
				180,
				68,
				brass(BRASS),
			);
		}
		pad(q, Vec3::Y * 0.235, vec3(w, 0.105, 1.14), Quat::IDENTITY, wood(0x502c24));
		q.arc(
			Vec3::Y * 0.54,
			vec3(w * 0.53, 0.71, 0.57),
			Quat::from_rotation_x(-FRAC_PI_2),
			198,
			95,
			wood(0x6a3524),
		);
		q.arc(
			Vec3::Y * 0.825,
			vec3(w * 0.532, 0.716, 0.025),
			Quat::from_rotation_x(-FRAC_PI_2),
			198,
			94,
			brass(BRASS),
		);
		for i in 0..n {
			let x = i as f32 - (n - 1) as f32 * 0.5;
			let turn = Quat::from_rotation_y(-0.18 * x);
			let extension = if i == 0 && n > 1 { 0.52 } else { 0. };
			pad(
				q,
				vec3(x, 0.396, 0.053 + extension * 0.5),
				vec3(1.03, 0.245, 1.01 + extension),
				Quat::IDENTITY,
				linen(accent),
			);
			pad(
				q,
				vec3(x, 0.685, -0.435 + 0.106 * x * x),
				vec3(1.02, 0.63, 0.317),
				turn * Quat::from_rotation_x(-0.18),
				linen(accent),
			);
			if i % 2 == 0 {
				pad(
					q,
					vec3(x + 0.09, 0.696, -0.112),
					vec3(0.52, 0.45, 0.21),
					turn * Quat::from_rotation_x(-0.28)
						* Quat::from_rotation_z(if i == 0 { 0.17 } else { -0.23 }),
					cloth(if i == 0 { PAPAYA } else { GUAVA }),
				);
			}
		}
	});
}

fn living(q: &mut Quarter) {
	q.block(vec3(0., 0.05, 0.2), vec3(5.6, 0.046, 4.4), linen(0xa34a36));
	for side in [-1., 1.] {
		for j in 0..=1 {
			q.block(
				vec3(0., 0.079, 0.2 + side * (2.04 - j as f32 * 0.13)),
				vec3(5.34, 0.012, 0.047),
				LIME,
			);
		}
		for k in 0..16 {
			q.rot(
				vec3(-2.4 + k as f32 * 0.32, 0.084, 0.2 + side * 1.74),
				vec3(0.135, 0.015, 0.135),
				Quat::from_rotation_y(PI * 0.25),
				PAPAYA,
			);
		}
	}
	low_seat(q, 0., -1.26, 0., 3, OCEAN);
	low_seat(q, -2.17, 0.72, 1.97, 1, BRASS);
	let center = vec3(0.46, 0.08, 0.58);
	q.cone(center + Vec3::Y * 0.2, 0.49, 0.23, 0.41, wood(TEAK));
	q.cylinder(center + Vec3::Y * 0.385, 0.804, 0.048, brass(BRASS));
	q.cylinder(center + Vec3::Y * 0.441, 0.84, 0.067, marble(0xefd7b1));
	q.block(center + vec3(0.33, 0.51, 0.2), vec3(0.43, 0.065, 0.52), CHALK);
	q.block(center + vec3(0.33, 0.55, 0.2), vec3(0.45, 0.018, 0.54), OCEAN);
	q.cone(center + vec3(-0.32, 0.54, -0.04), 0.15, 0.3, 0.13, LIME);
	for i in 0..6 {
		let a = i as f32 * TAU / 6.;
		q.ball(
			center + vec3(-0.32 + 0.16 * a.cos(), 0.62, -0.04 + 0.16 * a.sin()),
			Vec3::splat(0.094),
			if i % 2 == 0 { GUAVA } else { BRASS },
		);
	}
	// Triptych of overlapping suns and low hills.
	for i in 0..3 {
		let x = -0.54 + i as f32 * 1.27;
		q.block(vec3(x, 2.02, -3.47), vec3(1.19, 1.94, 0.11), wood(TEAK));
		q.block(vec3(x, 2.02, -3.4), vec3(1.07, 1.82, 0.038), LIME);
		q.ball(vec3(x, 2.39, -3.36), vec3(0.39, 0.39, 0.038), [GUAVA, PAPAYA, OCEAN][i]);
		q.ball(vec3(x, 1.61, -3.34), vec3(0.47, 0.46, 0.038), [OCEAN, GUAVA, BRASS][i]);
		q.block(vec3(x, 1.32, -3.30), vec3(1.07, 0.41, 0.049), SHADE);
	}
	// Bed and linen in the screened alcove.
	q.block(vec3(7.7, 0.22, -1.73), vec3(2.3, 0.44, 3.), wood(TEAK));
	q.block(vec3(7.7, 0.56, -1.73), vec3(2.23, 0.26, 2.95), LIME);
	q.block(vec3(7.7, 0.71, -1.28), vec3(2.26, 0.11, 2.08), cloth(OCEAN));
	for x in [7.17, 8.23] {
		q.ball(vec3(x, 0.81, -2.74), vec3(0.52, 0.17, 0.32), CHALK);
	}
	// Open kitchen wall to the right of the entrance.
	for i in 0..5 {
		let p = vec3(7.0 + i as f32 * 0.69, 0., 3.86);
		q.block(p + Vec3::Y * 0.47, vec3(0.66, 0.94, 0.81), wood(TEAK));
		q.block(p + vec3(0., 0.78, -0.45), vec3(0.29, 0.045, 0.07), BRASS);
		q.block(p + Vec3::Y * 2.35, vec3(0.67, 0.9, 0.49), LIME);
	}
	q.block(vec3(8.38, 0.99, 3.86), vec3(3.55, 0.1, 0.91), flagstone(CHALK));
	for x in [9.1, 9.64] {
		q.cylinder(vec3(x, 1.06, 3.86), 0.2, 0.05, INK);
	}
}

fn studio(q: &mut Quarter, model: fn(&mut Quarter, f32)) {
	// Architect's pin board. The plan and a stepped elevation show two
	// scales of the same project as the model on the work table.
	q.block(vec3(1., 1.96, -3.43), vec3(4.28, 2.31, 0.15), wood(TEAK));
	q.block(vec3(1., 1.96, -3.34), vec3(4.14, 2.17, 0.052), 0x274560);
	for i in -4..=4 {
		q.block(vec3(1., 1.96 + 0.224 * i as f32, -3.307), vec3(3.94, 0.012, 0.014), 0x577e89);
	}
	for i in -8..=8 {
		q.block(vec3(1. + 0.224 * i as f32, 1.96, -3.305), vec3(0.012, 1.97, 0.019), 0x577e89);
	}
	for (x, h, w) in [
		(-0.31, 0.49, 0.67),
		(0.31, 1.18, 0.52),
		(0.31, 1.41, 0.31),
		(0.31, 1.64, 0.14),
		(0.87, 0.82, 0.49),
	] {
		for side in [-1., 1.] {
			q.block(vec3(x + side * w * 0.5, 1.17 + h * 0.5, -3.28), vec3(0.028, h, 0.022), LIME);
		}
		q.block(vec3(x, h + 1.17, -3.28), vec3(w, 0.03, 0.02), LIME);
	}
	q.block(vec3(0.24, 1.17, -3.27), vec3(1.99, 0.032, 0.025), LIME);
	for i in 0..3 {
		for j in 0..3 {
			let tint = if i == 1 && j == 1 { PAPAYA } else { CHALK };
			q.block(
				vec3(1.63 + i as f32 * 0.48, 1.47 + j as f32 * 0.53, -3.28),
				vec3(0.36, 0.39, 0.024),
				tint,
			);
			q.block(
				vec3(1.63 + i as f32 * 0.48, 1.47 + j as f32 * 0.53, -3.26),
				vec3(0.28, 0.3, 0.022),
				SHADE,
			);
		}
	}
	// Two paired stations beside the shared model table.
	for x in [-3.28, 0.92] {
		q.section(vec3(x, 0.025, -1.56), 0., |q| {
			desk(q, 2.62, 1.06);
			for dx in [-0.58, 0.58] {
				let p = vec3(dx, 0.8, -0.18);
				q.block(p + Vec3::Y * 0.2, vec3(0.09, 0.4, 0.11), INK);
				q.block(p + Vec3::Y * 0.05, vec3(0.38, 0.045, 0.32), INK);
				q.block(p + Vec3::Y * 0.53, vec3(0.91, 0.59, 0.14), INK);
				q.block(p + vec3(0., 0.53, 0.08), vec3(0.83, 0.5, 0.025), 0x37526a);
				for i in 0..6 {
					q.block(
						p + vec3(-0.11, 0.37 + i as f32 * 0.06, 0.103),
						vec3(0.31 + 0.047 * (i % 3) as f32, 0.021, 0.014),
						if i % 3 == 0 { PAPAYA } else { LAGOON },
					);
				}
				q.block(p + vec3(0., 0.048, 0.51), vec3(0.64, 0.045, 0.23), INK);
				swivel(q, vec3(dx, 0., 1.), PI);
			}
		});
	}
	// Shaded drafting lamp and a rack of rolled plans.
	q.cylinder(vec3(-2.18, 0.87, -1.36), 0.14, 0.064, INK);
	q.beam(vec3(-2.18, 0.9, -1.36), vec3(-2., 1.49, -1.36), 0.035, BRASS);
	q.beam(vec3(-2., 1.49, -1.36), vec3(-2.36, 1.69, -1.36), 0.036, BRASS);
	q.cone(vec3(-2.36, 1.64, -1.36), 0.16, 0.079, 0.21, PAPAYA);
	q.cone(vec3(-1.12, 0.33, -2.45), 0.23, 0.3, 0.66, INK);
	for k in 0..8 {
		let phi = k as f32 * TAU / 8.;
		let h = 0.99 + 0.13 * (k % 3) as f32;
		q.cylinder(
			vec3(-1.12 + 0.19 * phi.cos(), h * 0.5, -2.45 + 0.19 * phi.sin()),
			0.069,
			h,
			LIME,
		);
	}
	q.section(vec3(-0.34, 0.024, 1.48), 0., |q| {
		desk(q, 3.39, 1.36);
		q.block(vec3(0., 0.845, 0.), vec3(1.93, 0.08, 1.03), OCEAN);
		q.section(vec3(0., 0.886, -0.03), 0., |q| model(q, 0.016));
		for (x, z, h) in
			[(-0.68, -0.14, 0.42), (-0.48, 0.19, 0.27), (0.5, -0.18, 0.36), (0.65, 0.16, 0.24)]
		{
			q.block(vec3(x, 0.885 + h * 0.5, z), vec3(0.26, h, 0.19), cast(LIME));
			for i in 1..5 {
				q.block(
					vec3(x, 0.885 + h * i as f32 * 0.2, z),
					vec3(0.287, 0.012, 0.21),
					brass(BRASS),
				);
			}
		}
		for x in [-1.29, 1.31] {
			q.block(vec3(x, 0.82, 0.), vec3(0.42, 0.027, 0.68), LIME);
			q.block(vec3(x, 0.845, 0.), vec3(0.36, 0.027, 0.54), 0x317499);
		}
		swivel(q, vec3(-2.13, 0., 0.), FRAC_PI_2);
		swivel(q, vec3(-0.94, 0., 1.12), PI);
	});
}

fn desk(q: &mut Quarter, w: f32, d: f32) {
	pad(q, vec3(0., 0.768, 0.), vec3(w, 0.073, d), Quat::IDENTITY, wood(0xa96438));
	pad(q, vec3(0., 0.722, 0.), vec3(w - 0.025, 0.023, d - 0.025), Quat::IDENTITY, brass(BRASS));
	for side in [-1., 1.] {
		q.arc(
			vec3(side * (w * 0.5 - 0.38), 0., 0.),
			vec3(0.36, 0.73, d * 0.32),
			Quat::IDENTITY,
			180,
			89,
			brass(0x8a6039),
		);
	}
}

fn swivel(q: &mut Quarter, p: Vec3, yaw: f32) {
	q.section(p, yaw, |q| {
		q.cone(Vec3::Y * 0.235, 0.102, 0.057, 0.41, alloy(INK));
		q.cylinder(Vec3::Y * 0.415, 0.224, 0.054, brass(BRASS));
		q.cylinder(Vec3::Y * 0.029, 0.294, 0.058, brass(BRASS));
		pad(q, Vec3::Y * 0.49, vec3(0.657, 0.157, 0.593), Quat::IDENTITY, linen(0xb56543));
		q.arc(
			Vec3::Y * 0.74,
			vec3(0.372, 0.342, 0.5),
			Quat::from_rotation_x(-FRAC_PI_2),
			164,
			91,
			wood(0x723829),
		);
		q.arc(
			Vec3::Y * 0.82,
			vec3(0.329, 0.304, 0.376),
			Quat::from_rotation_x(-FRAC_PI_2),
			125,
			77,
			linen(GUAVA),
		);
	});
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn fitted_suites_open_onto_complete_balconies() {
		for seed in [17, 73, u32::MAX] {
			for kind in [QuarterKind::PalmCourt, QuarterKind::LoomGate] {
				let q = Quarter::generate(kind, seed);
				let mut count = 0;
				for deck in q.parts.iter().filter(|p| p.form == Form::Palm(PalmSkin::Landing)) {
					count += 1;
					assert_eq!(
						deck.center.y,
						STOREY + if kind == QuarterKind::LoomGate { 0.02 } else { 0. }
					);
					assert_eq!(deck.scale, Vec3::ONE);
					for skin in [PalmSkin::Parapet, PalmSkin::Rail, PalmSkin::Shutter] {
						assert!(q.parts.iter().any(|p| p.form == Form::Palm(skin)
							&& p.center == deck.center
							&& p.rotation == deck.rotation
							&& p.scale == deck.scale));
					}
				}
				assert_eq!(count, 2);
			}
		}
	}

	#[test]
	fn both_walks_clear_the_cloth_and_keep_their_own_views() {
		let mut names = std::collections::HashSet::new();
		for kind in [QuarterKind::PalmCourt, QuarterKind::LoomGate] {
			let q = Quarter::generate(kind, 73);
			assert!(q.views.iter().all(|v| names.insert(v.name)));
			let mut panels = 0;
			for part in &q.parts {
				let Form::Palm(PalmSkin::Mantle(drape)) = part.form else { continue };
				panels += 1;
				assert!(q.parts.iter().any(|p| p.form == Form::Palm(PalmSkin::Border(drape))
					&& p.center == part.center
					&& p.scale == part.scale
					&& p.rotation == part.rotation));
				for i in 0..=24 {
					for j in 0..=32 {
						let pos = drape.point(i as f32 / 24., j as f32 / 32.);
						let p = part.center + part.rotation * (part.scale * pos);
						assert!(p.y > 7., "{kind:?}: {p}");
					}
				}
			}
			assert_eq!(panels, 4);
		}
	}
}
