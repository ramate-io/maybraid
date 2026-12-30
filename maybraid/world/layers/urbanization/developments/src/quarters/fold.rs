//! A deep-space settlement descended from a magnetic launch trench.
//! Tangential housing follows the old coils. Lifts carry the inhabited
//! terraces above the rail, leaving the centre clear for the flight line.
use super::*;
use bevy_math::vec3 as v;
const SILT: u32 = 0xb7a993;
const BLACK: u32 = alloy(0x263032);
const SHELL: u32 = 0xe5d7ba;
const LIGHT: u32 = glow(0x8de3e3);
const RUST: u32 = 0x954529;
const BRONZE: u32 = brass(0xb76c35);

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let h = SeededHash::new(seed);
	q.block(v(0., -4.2, 0.), v(132., 8., 132.), basalt(0x453e39));
	for s in [-1., 1.] {
		q.block(v(s * 36., 0.42, 0.), v(60., 1.4, 132.), basalt(0xb59c7e));
		q.block(v(s * 4.6, -0.04, 0.), v(0.7, 0.4, 132.), BLACK);
		q.block(v(s * 4.6, 0.17, 0.), v(0.068, 0.062, 132.), LIGHT);
		for i in 0..5 {
			let z = 52. - i as f32 * 26.;
			let n =
				if i == 4 { 13 } else { 4 + (h.unit(40 + i + (s > 0.) as u32 * 8) * 6.) as usize };
			let at = v(32. * s, 1.1, z);
			q.section(at, if s > 0. { 0. } else { PI }, |q| stack(q, n, i));
			let p = v(10.9 * s, 1.12, z);
			q.cone(p + Vec3::Y * 0.42, 2.1, 2.4, 0.84, SILT);
			q.trees.push(p + Vec3::Y * 0.84);
		}
		// Freight lifts feed the back of every stack.
		for i in 0..9 {
			let ht = 22. + h.unit(98 + i + (s > 0.) as u32 * 9) * 43.;
			q.section(v(s * 56., 1., -55. + 13.5 * i as f32), 0., |q| {
				q.batter(Vec3::Y * ht * 0.5, v(11.7, ht, 10.7), 0.62, basalt(0x625c52));
				q.block(v(-s * 4.4, ht * 0.5, 0.), v(2.6, ht + 1., 2.4), BLACK);
				for j in 0..(ht / 4.) as usize {
					q.block(v(-s * 5.83, j as f32 * 4. + 1., 0.), v(0.18, 0.25, 1.89), LIGHT);
				}
			});
		}
	}
	for i in 0..4 {
		let z = 39. - 26. * i as f32;
		let rise = 23. + i as f32 * 7.;
		for s in [-1., 1.] {
			q.batter(v(s * 17.8, rise * 0.5, z), v(5.4, rise, 3.5), 0.6, RUST);
			q.arc(
				v(0., rise, z + s * 1.38),
				v(18.4, 17. + i as f32 * 3., 0.68),
				Quat::IDENTITY,
				180,
				91,
				BLACK,
			);
			q.arc(
				v(0., rise, z + s * 1.38),
				v(16.8, 15.5 + i as f32 * 2.73, 0.27),
				Quat::IDENTITY,
				180,
				99,
				LIGHT,
			);
		}
		q.batter(v(0., rise, z), v(40., 2.6, 4.), 0.72, SILT);
		q.block(v(0., rise, z + 1.83), v(36., 0.62, 0.11), BLACK);
		for j in -9..=9 {
			let x = j as f32 * 1.6;
			let top = rise + (16. + i as f32 * 2.87) * (1. - (x / 17.5).powi(2)).sqrt();
			for dz in [-1.39, 1.39] {
				q.beam(v(x, rise, z + dz), v(x, top, z + dz), 0.086, BRONZE);
			}
		}
	}
	for (z, y, angle) in [(22., 9., 0.06), (-24., 20., 3.21)] {
		q.section(v(0., y, z), angle, |q| meridian::ship(q, alloy(0x985338)));
	}
	q.view("terrace", v(4., 13., 41.), v(26., 12., 26.), 1.02);
	q.view("fold", v(71., 77., 106.), v(0., 26., 0.), 0.98);
	q.view("rail", v(-3.3, 4.8, 63.), v(4., 24., -12.), 1.22);
	q.view("lifts", v(-9., 28., 27.), v(32., 29., -13.), 1.12);
}
const PITCH: f32 = 4.1;

// All storeys share the core and circulation strip. The long western
// opening faces the rail in local space. Rooms fan out beyond the strip.
#[derive(Debug, Clone, Copy)]
struct Floor {
	reach: f32,
	studio: bool,
}

impl Floor {
	fn at(k: usize, n: usize, id: u32) -> Self {
		let t = k as f32 / n as f32;
		Self { reach: 11. + 3.8 * (t * PI).sin(), studio: (k + id as usize) % 3 == 0 }
	}

	fn build(self, q: &mut Quarter) {
		let r = self.reach;
		let turn = Quat::from_rotation_z(FRAC_PI_2) * Quat::from_rotation_y(FRAC_PI_2);
		// The open chord meets a rectangular lift lobby. The outer wall
		// stops at sill height, with a separate deep lintel above the view.
		for (y, rx, rz, d, inner, mat) in [
			(-0.19, r + 1.24, 11.76, 0.38, 24, SHELL),
			(0.44, r, 10.7, 0.88, 96, ashlar(0xb4a080)),
			(0.91, r + 0.18, 10.88, 0.084, 93, BRONZE),
			(3.49, r, 10.7, 0.47, 94, BLACK),
		] {
			q.arc(Vec3::Y * y, v(rz, rx, d), turn, 180, inner, mat);
		}
		q.block(v(-1., -0.18, 0.), v(7.2, 0.36, 21.4), SILT);
		for j in -4..=4 {
			let a = j as f32 * PI / 8.;
			let p = v(-a.cos() * (r - 0.32), 1.89, a.sin() * 10.38);
			q.rot(p, v(0.52, 3.8, 0.21), Quat::from_rotation_y(a), BLACK);
		}
		// The passage along the lift wall serves both end bays and a
		// shared table in the middle. Studios omit the north divider.
		for s in [-1., 1.] {
			q.block(v(0., 1.88, s * 5.97), v(0.36, 3.76, 9.41), basalt(0x696459));
			q.block(v(1.18, 1.37, s * 1.42), v(2.36, 2.74, 0.21), BLACK);

			if !self.studio || s < 0. {
				let outer = (r - 0.31) * (1. - (4.46f32 / 10.7).powi(2)).sqrt();
				q.block(
					v(-(4. + outer) * 0.5, 1.83, 4.46 * s),
					v(outer - 4., 3.66, 0.19),
					wood(0x714632),
				);
				q.batter(v(-5., 0.26, 7. * s), v(3.17, 0.52, 1.96), 0.87, wood(0x603526));
				q.ball(v(-5., 0.58, 7. * s), v(1.65, 0.23, 1.04), cloth(0xb57950));
			} else {
				q.block(v(-4., 0.52, 7.), v(4., 1.04, 1.16), wood(0x684433));
				q.block(v(-4., 1.41, 7.45), v(3.51, 0.74, 0.1), glaze(0x225151));
			}
			q.arc(
				v(-6.5, 0.35, s * 1.95),
				v(1.83, 0.88, 0.7),
				Quat::from_rotation_x(s * FRAC_PI_2),
				155,
				47,
				cloth(0x943c2c),
			);
		}
		q.block(v(1.18, 2.87, 0.), v(2.36, 0.23, 3.05), BRONZE);
		q.cone(v(-6.5, 0.43, 0.), 0.59, 0.23, 0.86, BLACK);
		q.cylinder(v(-6.5, 0.9, 0.), 1.21, 0.13, marble(0xe5ca9f));
	}
}

fn stack(q: &mut Quarter, n: usize, id: u32) {
	let y = n as f32 * PITCH;
	for k in 0..n {
		q.section(Vec3::Y * (k as f32 * PITCH + 0.38), 0., |q| {
			Floor::at(k, n, id).build(q);
			if id == 1 && k == 2 && !q.views.iter().any(|v| v.name == "loft") {
				q.view("loft", v(-2.39, 1.59, 3.4), v(-10., 1.57, -0.75), 1.24);
			}
		});
	}
	let turn = Quat::from_rotation_z(FRAC_PI_2) * Quat::from_rotation_y(FRAC_PI_2);
	q.arc(
		Vec3::Y * (y + 0.19),
		v(11.9, Floor::at(n - 1, n, id).reach + 1.21, 0.38),
		turn,
		180,
		24,
		SHELL,
	);
	q.block(v(-1., y + 0.19, 0.), v(7.2, 0.38, 21.4), SILT);
	q.batter(v(6., y * 0.55, 0.), v(8., y * 1.1, 13.), 0.98, BLACK);
	for j in -2..=2 {
		q.blade(
			v(6., y * 1.08, j as f32 * 1.45),
			v(2.25, 6.5 + j as f32, 0.53),
			Quat::from_rotation_z(0.19),
			BRONZE,
		);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_storey_has_windows_a_lobby_and_a_fitted_room() {
		let mut q = Quarter::default();
		stack(&mut q, 13, 1);
		for k in 0..13 {
			let y = k as f32 * PITCH + 0.38;
			let layer = || q.parts.iter().filter(|p| (0.0..3.8).contains(&(p.center.y - y)));
			let sill = layer()
				.find(|p| matches!(p.form, Form::Arc { degrees: 180, inner: 96 }))
				.unwrap();
			let head = layer()
				.find(|p| matches!(p.form, Form::Arc { degrees: 180, inner: 94 }))
				.unwrap();
			assert!(head.center.y - sill.center.y - (head.scale.z + sill.scale.z) * 0.5 > 2.25);
			let beds = layer().filter(|p| p.form == Form::Ellipsoid).count();
			assert_eq!(beds, if Floor::at(k, 13, 1).studio { 1 } else { 2 });
			// The two lift jambs give access to the strip behind the dividers.
			let jambs =
				layer().filter(|p| p.form == Form::Block && p.center.x > 0.5 && p.scale.y > 2.);
			assert_eq!(jambs.clone().count(), 2);
			assert!(jambs.into_iter().all(|p| p.center.z.abs() - p.scale.z * 0.5 >= 1.3));
		}
	}
}
