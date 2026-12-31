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
		q.block(v(s * 28.7, (SPRING + foot) * 0.5, z), v(9.4, SPRING - foot, depth), stone);
		if open {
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
		q.block(v(s * (33.4 + width * 0.5), 44.4, z), v(width, 19.2, depth), stone);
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
		// The dark setback between the fins is just one continuous wall.
		let front = z + sign * 2.5;
		q.block(v(x, 46., front + sign * 0.12), v(29., 9., 0.24), INK);
		for k in -6..=6 {
			q.block(v(x + 2.32 * k as f32, 46., front + sign * 0.75), v(1.26, 9., 1.5), WHITE);
		}
		q.block(v(x, 41.32, front + sign * 0.9), v(30., 0.36, 1.8), PEARL);
		q.block(v(x, 41.03, front + sign * 0.4), v(29., 0.19, 0.8), COPPER);
		q.block(v(x, 50.81, front + sign * 0.9), v(30., 0.62, 1.8), WHITE);
	}
}

// Use the larger interval between the three transverse streets. Even the
// tightest seed has 15 m between centres here.
pub(super) fn garden_z([a, b, c]: [f32; 3]) -> f32 {
	if a - b >= b - c {
		(a + b) * 0.5
	} else {
		(b + c) * 0.5
	}
}

pub(super) fn garden(q: &mut Quarter, crossings: [f32; 3]) {
	let z = garden_z(crossings);
	q.section(v(0., 0., z), 0., |q| {
		// The water, seat edges and planting form concentric terraces. Open
		// ends let a visitor enter the walk from either transverse street.
		let center = 18.;
		let turn = Quat::from_rotation_y(-FRAC_PI_2) * Quat::from_rotation_x(FRAC_PI_2);
		let mut band = |radius: f32, inner: u8, degrees: u16, bottom: f32, top: f32, mat| {
			q.arc(
				v(center, (bottom + top) * 0.5, 0.),
				v(radius, radius, top - bottom),
				turn,
				degrees,
				inner,
				mat,
			);
		};
		band(14.5, 21, 50, 0., 0.037, flagstone(0xc8b695));
		band(14., 81, 42, 0., 0.17, PEARL);
		band(13.97, 98, 42, 0.17, 0.25, WHITE);
		band(13.68, 86, 42, 0.17, 0.2, Finish::Pool.tint(0x3b827e));
		band(11.8, 96, 42, 0.17, 0.25, WHITE);
		band(9.5, 62, 66, 0., 0.37, PEARL);
		band(9.62, 94, 66, 0.37, 0.46, WHITE);
		band(9.04, 75, 66, 0.37, 0.42, matte(0x58804c));
		band(7.94, 77, 66, 0.37, 0.76, WHITE);
		band(7.97, 93, 66, 0.76, 0.83, wood(0xba7951));
		band(7.4, 86, 66, 0.76, 0.81, matte(0x47623d));
		// A shared terrace ties the root wells together.
		band(6.67, 52, 102, 0., 1.04, PEARL);
		band(6.71, 94, 102, 1.04, 1.12, WHITE);
		band(6.3, 56, 102, 1.04, 1.08, matte(0x43634a));
		for sign in [-1., 1.] {
			let angle = sign * 21_f32.to_radians();
			let cap = v(center - 12.66 * angle.cos(), 0., 12.66 * angle.sin());
			q.cylinder(cap + Vec3::Y * 0.119, 1.35, 0.238, WHITE);
			q.cylinder(cap + Vec3::Y * 0.226, 1.08, 0.03, Finish::Pool.tint(0x3b827e));
			q.cylinder(cap + Vec3::Y * 0.29, 0.31, 0.12, COPPER);
			q.ball(cap + Vec3::Y * 0.35, v(0.21, 0.09, 0.21), LAMP);
		}
		for i in -1..=1 {
			let angle = i as f32 * 0.64;
			let p = v(center - 4.95 * angle.cos(), 0., 4.95 * angle.sin());
			q.cylinder(p + Vec3::Y * 0.58, 1.35, 1.16, PEARL);
			q.cylinder(p + Vec3::Y * 1.19, 1.39, 0.12, WHITE);
			q.cylinder(p + Vec3::Y * 1.25, 1.24, 0.045, matte(0x4b6236));
			q.trees.push(q.point(p + Vec3::Y * 1.27));
		}
		// Use the tapered frustum's two mesh resolutions for the reeds.
		// Only draw them from the paths and the nearby gallery.
		q.group(Detail::Circulation, |q| {
			for j in 0..21 {
				let a = (j as f32 - 10.) * 0.052;
				let p = v(center - 8.57 * a.cos(), 0.42, 8.57 * a.sin());
				for k in 0..5 {
					let spin = j as f32 * 3.7 + k as f32 * 2.4;
					let h = 0.22 + 0.13 * spin.sin();
					let rot = Quat::from_rotation_y(spin) * Quat::from_rotation_z(-0.74);
					q.instance(
						Form::Frustum(50),
						p + rot * Vec3::Y * h,
						v(0.044, h * 2.1, 0.125),
						rot,
						[0x466c50, 0x91a552, 0x417264, 0x718c43, 0xb5b369][k],
					);
				}
			}
		});
		q.view("meridian-garden", v(0.3, 4.1, 9.5), v(9., 2.25, 0.), 1.02);
		q.view("meridian-bench", v(9.1, 1.24, -2.95), v(5., 1.75, 4.6), 1.27);
		q.view("meridian-terrace", v(-16.38, 6.67, 6.8), v(9., 2.2, 0.), 0.61);
	});
}
