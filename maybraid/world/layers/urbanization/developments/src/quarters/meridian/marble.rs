//! The high vault springs above the berth roofs. Its supports stay inside
//! the original pier lines so the lower streets can serve either building.
use super::*;

const WHITE: u32 = marble(0xfffef9);
const PEARL: u32 = marble(0xe4e9eb);
const SPRING: f32 = 54.;
const RADIUS: f32 = 60.;
const THROAT: f32 = 24.;

pub(super) fn station(q: &mut Quarter, i: usize, z: f32, open: bool) {
	// Full-depth end walls, with five pairs of narrow cuts through the roof.
	let end = i == 0 || i == 10;
	let depth = if i % 2 == 0 { 5. } else { 3.68 };
	let at = v(0., SPRING, z);
	let stone = if i % 2 == 0 { WHITE } else { PEARL };
	q.arc(at, v(RADIUS, RADIUS, depth), Quat::IDENTITY, 180, 40, stone);
	let foot = if open { 11. } else { 0. };
	for s in [-1., 1.] {
		// Small, deep archways mark the transfer between the quays.
		// The switchback occupies the core of three piers. The lower
		// transfer at -15 passes underneath its first flight.
		if (-15. ..=-5.).contains(&z) {
			if !open {
				q.block(v(s * 28.7, GALLERY * 0.5, z), v(9.4, GALLERY, 5.), stone);
			}
			q.block(v(s * 28.7, 52.25, z), v(9.4, 3.5, 5.), stone);
			if z != -5. {
				q.block(v(s * 33., 30.75, z), v(0.8, 39.5, 5.), PEARL);
			}
			if z == -10. {
				q.block(v(s * 33., 8.02, z), v(0.8, 5.96, 5.), PEARL);
			}
		} else {
			q.block(v(s * 28.7, (SPRING + foot) * 0.5, z), v(9.4, SPRING - foot, depth), stone);
		}
		if open && z != -15. && z != -5. {
			q.arc(
				v(s * 28.7, 8.56, z),
				v(2.5, 3.6, 9.4),
				Quat::from_rotation_y(FRAC_PI_2),
				180,
				78,
				PEARL,
			);
		}
		// A second, lower order sits outside the launch piers. Only
		// three transverse frames need feet on the riverbank.
		if i % 5 == 0 {
			side_arch(q, s, z, depth, end);
		}
		q.block(v(s * 22.8, (SPRING + foot) * 0.5, z), v(2.4, SPRING - foot, depth - 0.66), PEARL);
		q.block(
			v(s * 21.52, (SPRING + foot) * 0.5, z),
			v(0.17, SPRING - foot, 0.34),
			if open { OPAL } else { COPPER },
		);
	}
	q.arc(at, v(THROAT, THROAT, depth - 0.66), Quat::IDENTITY, 180, 90, PEARL);
	q.arc(at, v(21.68, 21.68, 0.34), Quat::IDENTITY, 180, 99, if open { OPAL } else { COPPER });
	// Recess the long flanks behind the two end elevations.
	for s in [-1., 1.] {
		let edge = if end { 65.8 } else { 60. };
		let width = edge - 33.4;
		// Continuous floor and soffit behind the open screens.
		let x = s * (33.4 + width * 0.5);
		q.block(v(x, 38.15, z), v(width, 6.7, 5.), stone);
		q.block(v(x, 52.25, z), v(width, 3.5, 5.), stone);
	}
	if end {
		let sign = if i == 0 { 1. } else { -1. };
		// Deeply recessed concentric archivolts. Carry the reveals down
		// the legs without stretching the street-level trim.
		for (r, inner, d, mat) in [
			(59., 97, 0.45, PEARL),
			(33.4, 98, 0.6, INK),
			(32.73, 89, 1.6, WHITE),
			(29.13, 98, 1.15, COPPER),
			(28.55, 84, 0.65, PEARL),
		] {
			let front = z + sign * (2.5 + d * 0.5);
			q.arc(v(0., SPRING, front), v(r, r, d), Quat::IDENTITY, 180, inner, mat);
			if r <= 33.4 {
				let width = r * (1. - inner as f32 * 0.01);
				for s in [-1., 1.] {
					q.block(
						v(s * (r - width * 0.5), SPRING * 0.5, front),
						v(width, SPRING, d),
						mat,
					);
				}
			}
		}
	}
	if i == 0 {
		// A single plumb line and sun hang high above the launch axis.
		let sun = v(0., 66., z);
		q.beam(sun, v(0., 76., z), 0.25, BRASS);
		q.ball(sun, Vec3::splat(4.8), brass(0xf1ad51));
		q.torus(sun, 5.32, 0.077, Quat::from_rotation_x(FRAC_PI_2), LAMP);
	}
}

fn side_arch(q: &mut Quarter, side: f32, z: f32, depth: f32, end: bool) {
	// Inner spring clears the upper walk. The outer foot starts
	// beyond the railing at 62.83 m and stays in the 66 m reservation.
	let x = side * 49.6;
	let at = v(x, 18.8, z);
	q.arc(at, v(16.2, 16.2, depth - 0.08), Quat::IDENTITY, 180, 84, WHITE);
	q.arc(at, v(13.64, 13.64, depth - 0.64), Quat::IDENTITY, 180, 96, COPPER);
	q.block(v(side * 64.5, 2.4, z), v(2.6, 32.8, depth - 0.08), WHITE);
	q.block(v(side * 34.7, 15., z), v(2.6, 7.6, depth - 0.08), WHITE);
	if end {
		let sign = if z > 0. { 1. } else { -1. };
		// Keep the view between the fins clear above the sill.
		let front = z + sign * 2.5;
		q.block(v(x, 42.03, front - sign * 0.15), v(32.4, 1.06, 0.3), TEAL);
		q.block(v(x, 42.59, front - sign * 0.15), v(32.4, 0.09, 0.44), COPPER);
		for dx in [-15.35, 15.35] {
			q.block(v(x + dx, 46., front - sign * 0.19), v(1.7, 9., 0.38), PEARL);
		}
		q.block(v(side * 65.56, 46., z), v(0.48, 9., 5.), PEARL);
		q.block(v(side * 62.9, 46., z - sign * 2.31), v(5.8, 9., 0.38), PEARL);
		for k in -6..=6 {
			q.block(v(x + 2.32 * k as f32, 46., front + sign * 0.75), v(1.26, 9., 1.5), WHITE);
		}
		q.block(v(x, 41.32, front + sign * 0.9), v(30., 0.36, 1.8), PEARL);
		q.block(v(x, 41.03, front + sign * 0.4), v(29., 0.19, 0.8), COPPER);
		q.block(v(x, 50.81, front + sign * 0.9), v(30., 0.62, 1.8), WHITE);
	}
}

pub(super) const LEVEL: f32 = 41.5;
pub(super) const FLIGHTS: usize = 8;
pub(super) const TREADS: usize = 24;
const RUN: f32 = 8.32 / TREADS as f32;
pub(super) const RISE: f32 = (LEVEL - GALLERY) / (FLIGHTS * TREADS) as f32;

pub(super) fn stair(side: f32, flight: usize, step: f32) -> Vec3 {
	let out = flight % 2 == 0;
	let x = if out { 26.4 } else { 30.5 };
	let z = if out { -7.5 - step * RUN } else { -15.82 + step * RUN };
	v(x * side, GALLERY + (flight as f32 * TREADS as f32 + step) * RISE, z)
}

pub(super) fn galleries(q: &mut Quarter, front: f32) {
	for s in [-1., 1.] {
		if front == 0. {
			q.block(v(s * 28.7, GALLERY - 0.17, -2.5), v(9.4, 0.34, 0.28), PEARL);
		}
		// Follow the lit edge of the crossing to the ascending flight.
		q.block(v(s * 23.12, GALLERY + 0.017, front), v(6.7, 0.044, 0.22), COPPER);
		q.block(
			v(s * 26.4, GALLERY + 0.028, (front - 7.5) * 0.5),
			v(0.22, 0.064, front + 7.5),
			OPAL,
		);
		for edge in [-1., 1.] {
			q.block(v(s * 26.4 + edge * 1.95, GALLERY + 1.72, -7.43), v(0.16, 3.44, 0.12), TEAL);
		}
		q.block(v(s * 26.4, GALLERY + 3.44, -7.43), v(4.06, 0.18, 0.19), LAMP);
		apron::rail(q, v(s * 24.1, LEVEL, -7.4), v(s * 28.44, LEVEL, -7.4));
		// Two flights per turn, reached from the first quay crossing.
		// The inner and outer walks stay connected at gallery level.
		for f in 0..FLIGHTS {
			for k in 0..TREADS {
				let p = stair(s, f, k as f32 + 0.5);
				q.block(
					p + Vec3::Y * (RISE * 0.5 - 0.13),
					v(3.74, 0.26, RUN + 0.002),
					if k % 5 == 0 { PEARL } else { flagstone(0xbfa987) },
				);
			}
			let a = stair(s, f, 0.);
			let b = stair(s, f, TREADS as f32);
			for offset in [-1.81, 1.81] {
				let d = v(offset, 0., 0.);
				q.beam(a + d, b + d, 0.18, TEAL);
				q.beam(a + d + Vec3::Y, b + d + Vec3::Y, 0.096, COPPER);
				for j in [0., 0.5, 1.] {
					let post = a.lerp(b, j) + d;
					q.beam(post, post + Vec3::Y, 0.09, INK);
				}
			}
			let (z, length) = if f % 2 == 0 { (-16.66, 1.68) } else { (-5., 5.) };
			q.block(v(s * 28.7, b.y - 0.18, z), v(9.4, 0.36, length), TEAL);
			q.block(v(s * 24.06, b.y + 0.34, z), v(0.12, 0.083, length), LAMP);
		}
		q.block(v(s * 28.45, (11. + LEVEL) * 0.5, -11.66), v(0.36, LEVEL - 11., 8.32), TEAL);
		q.block(v(s * 33., 25.7, -5.), v(0.8, 31.6, 5.), PEARL);
		q.block(v(s * 28.7, 30.7, -2.61), v(9.38, 39.6, 0.22), WHITE);
		q.block(v(s * 28.7, 30.7, -17.39), v(9.38, 39.6, 0.22), WHITE);
		// The east and west wings each have a promenade connecting
		// their front and rear screens. Leave a passage beside the desks.
		q.block(v(s * 59.76, 42.04, -20.), v(0.48, 1.08, 45.), PEARL);
		q.block(v(s * 59.76, 42.62, -20.), v(0.55, 0.1, 45.), COPPER);
		for i in -4..=4 {
			let z = -20. + 5. * i as f32;
			q.block(v(s * 59.58, 46., z), v(0.84, 9., 0.86), WHITE);
			q.block(v(s * 46.7, 50., z), v(26.6, 1., 0.81), PEARL);
			q.block(v(s * 46.7, 49.42, z), v(23., 0.16, 0.13), LAMP);
		}
		q.block(v(s * 38.6, LEVEL + 0.013, -20.), v(4.05, 0.029, 51.), tessera(0x34646b));
		q.section(v(s * 48., LEVEL, -20.), PI, |q| exhibit(q, s));
		for d in [-2.05, 2.05] {
			q.block(v(s * (38.6 + d), LEVEL + 0.02, -20.), v(0.14, 0.05, 51.), COPPER);
		}
		for z in [-31., -9.] {
			for x in [42., 54.] {
				q.batter(v(s * x, 46., z), v(1.11, 9., 1.5), 0.68, TEAL);
				q.block(v(s * x, 42., z), v(1.25, 1., 1.62), COPPER);
			}
			q.arc(v(48. * s, 45., z), v(6.55, 5., 1.12), Quat::IDENTITY, 180, 89, TEAL);
		}
	}
	q.view(
		"meridian-landing",
		v(20., GALLERY + 1.62, front + 0.87),
		v(27., GALLERY + 1.7, front - 2.5),
		1.31,
	);
	q.view("meridian-stair", v(26.4, GALLERY + 1.62, -5.3), v(26.4, GALLERY + 4.42, -13.), 1.26);
	q.view("meridian-screen", v(35., LEVEL + 1.62, -5.), v(49., LEVEL + 2.95, 2.9), 1.24);
	q.view("meridian-sill", v(36.92, LEVEL + 1.74, 6.79), v(35., LEVEL - 3.2, 30.), 1.39);
	q.view("meridian-promenade", v(38.7, LEVEL + 1.64, 1.), v(44.3, LEVEL + 2.45, -20.), 1.14);
	q.view("meridian-exhibit", v(39.1, LEVEL + 1.62, -14.), v(49., LEVEL + 3.7, -20.), 1.2);
	q.view("meridian-fins", v(30., 39., 40.), v(47., 46., 6.), 0.74);
	q.view("meridian-charts", v(51., LEVEL + 1.64, -32.), v(49., LEVEL + 1.8, -41.), 1.25);
}

// Shipwrights display the bare shell under its lofting frames. Reuse
// the same profiles as the working vessels without their fittings.
fn exhibit(q: &mut Quarter, side: f32) {
	q.group(Detail::Hall, |q| {
		let at = v(0., 4.67, 0.);
		let width = if side > 0. { 1.57 } else { 1.99 };
		q.instance(
			Form::Hull(Hull::Spine),
			at,
			v(width, 1.06, 15.8),
			Quat::IDENTITY,
			brass(0xbd6634),
		);
		q.instance(
			Form::Hull(Hull::Cabin),
			at + v(0., 0.79, -2.7),
			v(1.09, 0.86, 6.7),
			Quat::IDENTITY,
			glaze(0x135264),
		);
		for i in -2..=2 {
			let z = 2.7 * i as f32;
			let radius = 2.45 + 0.12 * i as f32;
			let center = at + Vec3::Z * z;
			q.torus(center, radius, 0.081, Quat::from_rotation_x(FRAC_PI_2), COPPER);
			q.beam(center + Vec3::Y * radius, v(0., 8.97, z), 0.12, INK);
			q.beam(center - Vec3::Y * radius, center, 0.11, TEAL);
		}
		for s in [-1., 1.] {
			q.block(v(s * 2.97, 0.39, 0.), v(0.69, 0.78, 12.2), TEAL);
			q.block(v(s * 2.97, 0.81, 0.), v(0.78, 0.09, 12.32), wood(0x9c5338));
			q.block(v(s * 2.97, 0.55, 0.), v(0.73, 0.06, 12.28), LAMP);
		}
	});
}

pub(super) fn furnish(q: &mut Quarter, front: bool) {
	for s in [-1., 1.] {
		q.section(v(s * 5.6, 0., 0.), if front { 0. } else { PI }, |q| {
			q.group(Detail::Workroom, |q| {
				q.block(
					v(0., 0.014, 0.),
					v(5.41, 0.031, 3.92),
					cloth(if front { 0x904636 } else { 0x225964 }),
				);
				for edge in [-1., 1.] {
					q.block(v(0., 0.035, edge * 1.83), v(5.38, 0.016, 0.091), cloth(0xe9ad5a));
				}
				furniture::table(q);
				if front {
					furniture::meal(q);
				} else {
					furniture::scrolls(q);
				}
				for sign in [-1., 1.] {
					q.block(v(0., 0.23, sign * 1.31), v(3., 0.46, 0.48), wood(0x86503d));
					q.block(
						v(0., 0.49, sign * 1.31),
						v(3., 0.09, 0.5),
						Finish::Linen.tint(0x245967),
					);
				}
			});
			q.beam(v(0., 8.46, 0.), v(0., 3.91, 0.), 0.074, COPPER);
			q.ball(v(0., 3.64, 0.), v(0.29, 0.69, 0.29), LAMP);
			q.torus(v(0., 3.48, 0.), 0.79, 0.072, Quat::IDENTITY, COPPER);
		});
	}
	q.light(v(0., 4., 0.), 0xffdfaf, 5400., 13.);
}
