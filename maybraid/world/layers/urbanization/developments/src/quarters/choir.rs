//! The listeners share a single building tradition. Their houses hang
//! below a common walkway and each household keeps a tuned sky horn.
use super::*;
use bevy_math::vec3 as v;

const BLUE: u32 = alloy(0x153445);
const BONE: u32 = 0xe6c794;
const AMBER: u32 = brass(0xe09240);
const PEARL: u32 = glow(0xffb569);
const JADE: u32 = 0x456358;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HornSkin {
	Shell,
	Lip,
	Lining,
}

impl HornSkin {
	/// Angular and longitudinal coordinates on a common swept shell.
	/// Trace the bore backwards so that the three skins join at the lip.
	pub fn point(self, a: f32, u: f32) -> Vec3 {
		let (t, depth) = match self {
			Self::Shell => (u, 0.),
			Self::Lip => (1., u),
			Self::Lining => (1. - u, 1.),
		};
		let curl = a * 9. - t * 3.8;
		let flare = t.powi(4);
		let wave = (3. * a + 0.34).sin();
		let r = (0.129 + 0.22 * t * t + 0.651 * flare)
			* (1. + 0.083 * curl.cos() + 0.077 * wave * t)
			- 0.028 * depth;
		let y = t + flare * (0.074 * wave + 0.043 * curl.cos() + 0.15 * a.sin());
		v(r * a.cos(), y, r * a.sin())
	}
}

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let h = SeededHash::new(seed);
	// Four bridges tie a winding walk to a central landing. The big bell has a
	// whole island to itself and a clear sightline across the forecourt.
	let islands = [
		(0., -45., 5.),
		(-20., -34., 6.),
		(-37., -12., 7.),
		(-39., 17., 6.),
		(-22., 39., 7.),
		(8., 43., 6.),
		(35., 30., 6.),
		(39., 3., 7.),
		(31., -26., 6.),
		(8., -18., 6.),
		(-7., 10., 12.),
	];
	let mut pads = Vec::new();
	for (i, (x, z, r)) in islands.into_iter().enumerate() {
		let k = i as u32 * 32;
		let p = v(
			x + 4. * (h.unit(k) - 0.5),
			if i == 0 { 7. } else { 7.7 + 2.1 * h.unit(k + 7) + if i == 10 { 1. } else { 0. } },
			z + 4. * (h.unit(k + 1) - 0.5),
		);
		let solo = i == 10;
		let rise = if solo { 32. } else { 10. + h.unit(k + 2) * 12. };
		let width = if solo { 14.8 } else { 5.1 + h.unit(k + 3) * 3.55 };
		let turn = if solo { 0.14 } else { (h.unit(k + 4) - 0.5) * 1.8 };
		q.section(p, turn, |q| {
			house(q, r, i % 3 != 1);
			if i == 0 {
				q.view("balcony", v(10., -2.4, 12.), v(0., -2.35, 0.), 0.9);
			}
			receiver(q, r, rise, width, 0.36 + h.unit(k + 5) * 0.43, i);
			if solo {
				q.view("choir", v(-32., 27., -91.), v(0., 13., -1.), 0.83);
				q.view("throat", v(2.8, 1.82, -6.25), v(-0.4, 1.46, 1.6), 1.21);
			}
		});
		pads.push((p, r));
		let bank = if i == 0 { Vec3::X } else { v(p.x, 0., p.z).normalize() };
		q.trees.push(v(p.x, 0., p.z) + bank * (r + 2.3));
	}
	for i in 0..10 {
		span(q, pads[i], pads[(i + 1) % 10]);
	}
	for i in [2, 4, 7, 9] {
		span(q, pads[i], pads[10]);
	}
	let start = pads[0].0 - Vec3::Z * 4.4;
	// Carry the open stair beneath the nominal datum to reach the bank.
	for i in 0..66 {
		let d = i as f32;
		q.block(start - v(0., d * 0.17 + 0.22, d * 0.34), v(3.8, 0.45, 0.38), basalt(0x9f8067));
	}
	q.view("vesper", v(65., 64., -91.), v(0., 14., 3.), 0.96);
	q.view("silk", v(0., 12., -65.), v(-6., 21., 10.), 0.92);
	let (a, b) = (pads[9].0, pads[10].0);
	q.view("crossing", a.midpoint(b) + Vec3::Y * 1.62, b + Vec3::Y * 9.5, 1.27);
}

fn house(q: &mut Quarter, r: f32, open: bool) {
	q.cone(v(0., -14., 0.), r * 0.49, r * 0.25, 20., basalt(0x755748));
	// A cut shell carries a crescent loggia. Exposed floors sit flush
	// with the sill, above the rounded stone keel.
	q.ball(v(0., -5.26, 0.), v(r * 0.85, 1.62, r * 0.85), basalt(0x725346));
	q.cylinder(v(0., -4.51, 0.), r * 0.93, 0.34, wood(0x7d4829));
	let flat = Quat::from_rotation_x(-FRAC_PI_2);
	if open {
		q.arc(v(0., -3.04, 0.), v(r * 0.8, r * 0.8, 2.64), flat, 230, 91, 0xa95534);
		q.arc(
			v(0., -3.43, 0.),
			v(r * 0.928, r * 0.928, 0.12),
			Quat::from_rotation_x(FRAC_PI_2),
			148,
			96,
			AMBER,
		);
		for i in -8..=8 {
			let a = i as f32 * 0.16;
			let foot = v(a.sin(), 0., a.cos()) * r * 0.91;
			q.beam(foot - Vec3::Y * 4.44, foot - Vec3::Y * 3.43, 0.072, BLUE);
		}
		for s in [-1., 1.] {
			q.batter(v(s * 1.64, -4.12, 0.29), v(0.94, 0.46, 2.5), 0.92, cloth(0x843727));
			q.arc_sail(
				v(s * r * 0.67, -1.6, 1.26),
				v(s * r * 0.43, -1.95, r * 0.7),
				1.75,
				0.24,
				cloth(0xbb7337),
			);
		}
		q.cylinder(v(0., -3.87, 0.66), 0.7, 0.95, wood(0x6c3e2e));
		q.ball(v(0., -2.5, 0.66), v(0.24, 0.44, 0.24), PEARL);
		q.beam(v(0., -2.4, 0.66), v(0., -1., 0.66), 0.04, AMBER);
	} else {
		q.cylinder(v(0., -3.04, 0.), r * 0.78, 2.65, 0x92422f);
	}
	for j in 0..16 {
		if open && !(3..=13).contains(&j) {
			continue;
		}
		q.section(Vec3::ZERO, j as f32 * TAU / 16., |q| {
			q.beam(v(0., -6.9, r * 0.46), v(0., -1., r * 0.95), 0.27, AMBER);
			let p = v(0., -3.02, r * 0.782);
			q.ball(p, v(0.57, 1.01, 0.18), BONE);
			q.ball(p + Vec3::Z * 0.08, v(0.43, 0.85, 0.16), if j % 4 == 0 { PEARL } else { BLUE });
		});
	}
	q.cone(v(0., -1.05, 0.), r * 0.76, r, 1.52, BLUE);
	q.cylinder(v(0., -0.17, 0.), r, 0.34, basalt(0xe2b58a));
	for y in [-0.38, -1.2] {
		q.torus(Vec3::Y * y, r + y * 0.49, 0.115, Quat::IDENTITY, AMBER);
	}
	// The open upper room looks out between the ribs of the instrument.
	q.cylinder(Vec3::Y * 0.21, r * 0.45, 0.42, wood(0x795341));
	for j in 0..24 {
		let t = TAU * j as f32 / 24.;
		q.rot(
			v(t.sin(), 0., t.cos()) * r * 0.27 + Vec3::Y * 0.43,
			v(r * 0.065, 0.014, r * 0.12),
			Quat::from_rotation_y(t + 0.42),
			cloth(if j % 3 == 0 { 0xaa4934 } else { 0x244056 }),
		);
	}
	for i in 0..8 {
		let dir = Quat::from_rotation_y(i as f32 * PI / 4.) * Vec3::Z;
		q.beam(dir * r * 0.63, dir * r * 0.31 + Vec3::Y * 4.85, 0.26, BLUE);
		q.ball(dir * r * 0.63 + Vec3::Y * 0.28, v(0.3, 0.58, 0.3), AMBER);
	}
	// Musicians sit facing the tuning table in pairs between the struts.
	for i in 0..8 {
		q.section(Vec3::ZERO, TAU * (i as f32 + 0.5) / 8., |q| {
			let p = v(0., 0.61, r * 0.354);
			q.batter(p, v(1.41, 0.41, 0.65), 0.93, wood(0x6f342b));
			for x in [-0.34, 0.34] {
				q.ball(
					p + v(x, 0.245, 0.),
					v(0.381, 0.138, 0.352),
					cloth(if i % 2 == 0 { 0xd7451c } else { 0x12757c }),
				);
			}
			let top = v(0., 3.6, r * 0.49);
			q.beam(top, top - Vec3::Y * 0.68, 0.045, AMBER);
			q.ball(top - Vec3::Y * 0.75, v(0.153, 0.279, 0.153), PEARL);
		});
	}
	q.cone(Vec3::Y * 0.85, r * 0.19, r * 0.132, 0.86, BLUE);
	q.cylinder(Vec3::Y * 1.31, r * 0.2, 0.13, wood(0x9e5e31));
	q.cylinder(Vec3::Y * 1.4, r * 0.169, 0.08, tile(0x3c6456));
	q.ball(Vec3::Y * 1.94, Vec3::splat(0.253), PEARL);
	for n in 0..18 {
		let rot = Quat::from_rotation_y(n as f32 * TAU / 18.);
		let p = rot * Vec3::Z * r * 0.14;
		q.cylinder(p + Vec3::Y * 1.59, 0.052, 0.37, AMBER);
		q.ball(p + Vec3::Y * 1.801, Vec3::splat(0.073), PEARL);
	}
	q.cone(Vec3::Y * 4.24, r * 0.78, r * 0.39, 1.32, BONE);
	q.torus(Vec3::Y * 3.6, r * 0.77, 0.16, Quat::IDENTITY, AMBER);
	q.torus(Vec3::Y * 3.38, r * 0.55, 0.072, Quat::IDENTITY, PEARL);
}

fn receiver(q: &mut Quarter, r: f32, height: f32, width: f32, pitch: f32, id: usize) {
	let origin = Vec3::Y * 5.2;
	q.ball(origin, v(r * 0.41, 1.44, r * 0.41), JADE);
	// Tilt the mouth back around its socket so an arriving pilot can see
	// the light inside. The mouth itself curls away from the walkway.
	let tilt = Quat::from_rotation_x(-pitch);
	let axis = tilt * Vec3::Y;
	let len = height - 4.;
	for (skin, c) in [
		(HornSkin::Shell, BONE),
		(HornSkin::Lip, AMBER),
		(HornSkin::Lining, if id % 3 == 0 { 0xb3402a } else { 0xd66c32 }),
	] {
		q.instance(Form::Horn(skin), origin, v(width, len, width), tilt, c);
	}
	// Trace the same twisting flutes as the shell, with hanging pendants
	// following gravity even when their support is tilted.
	for j in 0..9 {
		let point = |t: f32| {
			let angle = (j as f32 * TAU + t * 3.8) / 9.;
			origin + tilt * (HornSkin::Shell.point(angle, t) * v(width, len, width))
		};
		for i in 0..15 {
			q.beam(point(i as f32 / 15.), point((i + 1) as f32 / 15.), width * 0.014, AMBER);
		}
		// Inlaid veins stop short of the outer rim. Each follows a
		// trough of the bore and ends in a green enamel teardrop.
		let vein = |t: f32| {
			let a = (j as f32 * TAU + PI + t * 3.8) / 9.;
			let mut p = HornSkin::Lining.point(a, 1. - t);
			p.x *= 0.986;
			p.z *= 0.986;
			origin + tilt * (p * v(width, len, width))
		};
		for i in 12..27 {
			q.beam(vein(i as f32 / 30.), vein((i + 1) as f32 / 30.), width * 0.011, AMBER);
		}
		q.ball(vein(0.9), Vec3::splat(width * 0.036), JADE);
		q.ball(vein(0.9) + axis * width * 0.031, Vec3::splat(width * 0.014), PEARL);
		let p = point(1.);
		let drop = p - Vec3::Y * width * (0.29 + (j % 3) as f32 * 0.16);
		q.beam(p, drop, 0.052, AMBER);
		q.ball(drop, v(0.14, 0.38, 0.14), PEARL);
		q.cone(drop - Vec3::Y * 0.59, 0.085, 0.32, 0.88, JADE);
	}
	let orb = origin + axis * len * 1.07;
	q.beam(origin, origin + axis * len * 0.78, width * 0.027, AMBER);
	q.torus(origin + axis * len * 0.78, width * 0.13, width * 0.017, tilt, JADE);
	q.ball(orb, Vec3::splat(width * 0.134), PEARL);
	for side in [-1., 1.] {
		q.arc(
			orb,
			v(width * 0.29, width * 0.29, 0.16),
			tilt * Quat::from_rotation_z(side * 1.5),
			72,
			94,
			AMBER,
		);
	}
	if id == 10 {
		q.view(
			"clapper",
			orb + axis * width * 1.5 - Vec3::X * width * 0.46,
			orb - axis * 1.32,
			1.21,
		);
		q.light(orb, 0xffb14d, 39000., 22.);
	}
}

fn span(q: &mut Quarter, a: (Vec3, f32), b: (Vec3, f32)) {
	// Build to the chords, leaving a full shoe on the landing even
	// at the outsides of the parapets. Pitch just the span, not the pads.
	let mut run = b.0 - a.0;
	run.y = 0.;
	let d = run.normalize();
	let p = a.0 + d * (a.1 - 0.7);
	let l = p.distance(b.0 - d * (b.1 - 0.7));
	q.section(p, d.x.atan2(d.z), |q| {
		q.rotation *= Quat::from_rotation_x(-((b.0.y - a.0.y) / l).asin());
		for z in [0.24, l - 0.24] {
			q.block(v(0., 0.018, z), v(3.27, 0.087, 0.7), AMBER);
			for x in [-1.38, 1.38] {
				q.batter(v(x, 0.5, z), v(0.51, 1.34, 0.6), 0.65, basalt(0xc19367));
			}
		}
		q.block(v(0., -0.16, l * 0.5), v(3., 0.32, l), wood(0xa95831));
		for hand in [-1., 1.] {
			let x = hand * 1.39;
			q.block(v(x, 1.12, l * 0.5), v(0.13, 0.12, l), AMBER);
			q.block(v(x, -0.3, l * 0.5), v(0.29, 0.51, l), BLUE);
			for i in 0..=12 {
				let t = i as f32 / 12.;
				let u = 4. * t * (1. - t);
				let at = v(x, 0., t * l);
				q.beam(at + Vec3::Y * 1.12, at - Vec3::Y * (0.3 + 2.3 * u), 0.092, JADE);
				if i % 3 == 0 {
					q.ball(at + Vec3::Y * 1.21, Vec3::splat(0.132), PEARL);
				}
				if i > 0 {
					let s = (i - 1) as f32 / 12.;
					q.beam(
						at - Vec3::Y * (0.3 + 2.3 * u),
						v(x, -0.3 - 9.2 * s * (1. - s), l * s),
						0.151,
						AMBER,
					);
				}
			}
		}
	});
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn both_edges_of_a_pitched_deck_land_inside_the_pad() {
		for rise in [-2.2, 0., 2.2] {
			let mut q = Quarter::default();
			let a = v(1., 7., 3.);
			let b = v(-13., 7. + rise, 24.);
			span(&mut q, (a, 5.), (b, 7.));
			let deck = q.parts.iter().find(|p| p.scale.x == 3. && p.scale.y == 0.32).unwrap();
			for (end, pad, r) in [(-1., a, 5.), (1., b, 7.)] {
				let p = deck.center + deck.rotation * v(0., 0.16, end * deck.scale.z * 0.5);
				assert!((p.y - pad.y).abs() < 1e-4);
				for side in [-1., 1.] {
					let edge = p + deck.rotation * Vec3::X * 1.5 * side;
					assert!(edge.distance(pad) < r);
				}
			}
		}
	}
}
