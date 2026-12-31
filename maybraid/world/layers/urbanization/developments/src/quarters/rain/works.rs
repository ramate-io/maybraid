//! The escapement and the two maintenance stairs are fixed architecture.
use super::*;
const WHITE: u32 = marble(0xe0c5a5);
const BLUE: u32 = tessera(0x205668);

fn bearing(q: &mut Quarter, p: Vec3, r: f32, angle: f32) {
	let turn = Quat::from_rotation_z(angle);
	for (skin, mat) in [(RainSkin::Cup, JADE), (RainSkin::Lip, GOLD)] {
		q.instance(Form::Rain(skin), p, Vec3::splat(r), turn, mat);
	}
	let hub = p - Vec3::Z * r * 0.57;
	let axis = Quat::from_rotation_x(FRAC_PI_2);
	q.torus(hub, r * 0.591, r * 0.036, axis, INK);
	q.torus(hub, r * 0.48, r * 0.027, axis, GOLD);
	q.torus(hub, r * 0.17, r * 0.076, axis, WHITE);
	q.ball(hub, v(0.112, 0.112, 0.117) * r, JADE);
	for j in 0..7 {
		let a = j as f32 * TAU / 7. + angle;
		let ray = v(a.sin(), a.cos(), 0.) * r;
		let elbow = Quat::from_rotation_z(0.58) * ray;
		q.beam(hub + elbow * 0.15, hub + ray * 0.61, r * 0.039, GOLD);
		q.beam(hub + ray * 0.6, p + ray * 0.81, r * 0.053, INK);
	}
	let pointer = turn * Vec3::Y * r;
	q.beam(
		hub - pointer * 0.37 - Vec3::Z * r * 0.115,
		hub + pointer * 1.04 - Vec3::Z * r * 0.115,
		r * 0.056,
		WHITE,
	);
	q.ball(hub - pointer * 0.37 - Vec3::Z * r * 0.115, Vec3::splat(r * 0.099), GOLD);
}
fn pendulum(q: &mut Quarter, p: Vec3, len: f32, r: f32) {
	let bob = p - Vec3::Y * len;
	for s in [-1., 1.] {
		let x = Vec3::X * s * r * 0.42;
		q.beam(p + x, bob + x, 0.076, GOLD);
	}
	q.cone(bob, r * 0.47, r, 1.8 * r, INK);
	q.cylinder(bob + Vec3::Y * 0.88 * r, r, 0.17 * r, GOLD);
	q.cone(bob - Vec3::Y * r, 0.09 * r, 0.49 * r, 0.54 * r, JADE);
	q.torus(bob + Vec3::Y * r * 1.51, r * 0.68, r * 0.079, Quat::from_rotation_x(FRAC_PI_2), GOLD);
}

pub(super) fn build(q: &mut Quarter, seed: u32) {
	let h = SeededHash::new(seed);
	// The seven divisions repeat around an off-centre pointer. The big
	// ceramic cradle straddles the arch and casts a shadow over the pool.
	let phase = (h.unit(361) - 0.5) * 1.8;
	let dial = v(0., 26., 28.6);
	bearing(q, dial, 8.84, phase);
	q.beam(dial - Vec3::Z * 5., dial + Vec3::Z * 5.6, 1.22, INK);
	for (i, s) in [-1., 1.].into_iter().enumerate() {
		let axle = v(s * 8.78, if s > 0. { 22.7 } else { 18.25 }, 20.28);
		q.beam(axle, axle + Vec3::Z * 4.5, 0.69, INK);
		if s > 0. {
			bearing(q, axle, 3.45, phase + s * 0.96);
			q.arc(axle - Vec3::Z * 2.25, v(3.71, 3.71, 0.21), Quat::IDENTITY, 189, 94, BLUE);
		} else {
			// Three draw chains and a weighted yoke balance the smaller dial.
			let pivot = axle - Vec3::Z * 1.48;
			q.beam(axle, pivot, 0.77, GOLD);
			q.arc(pivot, v(3.51, 5.96, 0.89), Quat::IDENTITY, 184, 81, BLUE);
			q.arc(pivot - Vec3::Z * 0.47, v(3.57, 6.03, 0.16), Quat::IDENTITY, 184, 96, GOLD);
			q.beam(pivot - Vec3::X * 3.52, pivot + Vec3::X * 3.52, 0.37, INK);
			for k in [-1., 0., 1.] {
				let a = pivot + v(k * 2.08, if k == 0. { 5.43 } else { 4.27 }, 0.);
				q.beam(a, a.with_y(axle.y), 0.11, GOLD);
				q.torus(a - Vec3::Y * 1.59, 0.53, 0.115, Quat::from_rotation_x(FRAC_PI_2), WHITE);
			}
			pendulum(q, pivot - Vec3::X * 2.87, 9.4, 0.52);
		}
		pendulum(q, axle + v(0.83 * s, 1.39, -2.39), 6.8 + 4.6 * h.unit(140 + i as u32), 0.78);
		q.beam(axle + v(0.83 * s, 1.39, -2.39), axle + v(0.72 * s, 1.26, -0.11), 0.21, GOLD);
		q.arc_sail(
			axle + v(0., 1., 0.),
			v(s * 19.2, 13.6, 21.),
			2.04,
			3.05,
			Finish::Brocade.tint(0x933c32),
		);
		for j in [-1., 1.] {
			let anchor = v(s * (14.56 + 3.14 * j), 12.3, 20.36);
			q.beam(axle + v(0., 0., 1.63), anchor, 0.36, INK);
			q.beam(anchor, anchor + Vec3::Z * 3., 0.38, GOLD);
		}
		let face = v(s * 18.33, 7.55, 28.56);
		q.section(face, s * FRAC_PI_2, |q| {
			bearing(q, Vec3::ZERO, 2.47, phase - s * 0.46);
			q.beam(Vec3::Z * 1.7, Vec3::NEG_Z * 1.41, 0.44, INK);
			pendulum(q, v(1.34, 0., -0.64), 2.74, 0.57);
		});
		q.block(v(s * 14.46, 2.37, 29.22), v(10.1, 0.04, 14.11), flagstone(0xc58156));
		q.block(v(s * 14.45, 2.37, 36.63), v(3., 0.04, 0.87), flagstone(0xc58156));
		let stair = v(s * 15.25, COURT, 24.8);
		for j in 0..60 {
			let height = (WALK - COURT) * (j + 1) as f32 / 60.;
			q.block(
				stair + v(0., height * 0.5, (j as f32 + 0.5) * 0.26),
				v(2.61, height, 0.26),
				flagstone(0xd6a577),
			);
		}
		for side in [-1., 1.] {
			let foot = stair + v(1.2 * side, 1., 0.);
			q.beam(foot, foot + v(0., WALK - COURT, 15.6), 0.15, GOLD);
			for j in 0..=6 {
				q.block(
					foot + v(0., (WALK - COURT) * j as f32 / 6. - 0.5, 2.6 * j as f32),
					v(0.13, 1., 0.13),
					INK,
				);
			}
		}
		q.block(v(s * 15.25, WALK - 0.21, 40.9), v(2.66, 0.42, 1.), JADE);
		for j in 0..5 {
			let x = s * (4.5 + 9. * j as f32);
			let at = v(x, 0., 43.);
			q.batter(at + v(s * 4.5, 6.2, 0.), v(2.55, 12.4, 3.7), 0.7, CLAY);
			q.arc(
				at + Vec3::Y * 8.,
				v(4.62, 4.49, 2.76),
				Quat::IDENTITY,
				180,
				78,
				ashlar(0xcd9865),
			);
			for side in [-1., 1.] {
				q.arc(
					at + v(0., 8., 1.42 * side),
					v(4.61, 4.52, 0.16),
					Quat::IDENTITY,
					180,
					94,
					JADE,
				);
			}
		}
	}
	q.batter(v(0., 6.2, 43.), v(2.55, 12.4, 3.7), 0.7, CLAY);
	q.block(v(0., WALK - 0.69, 43.), v(90., 1.38, 3.2), CLAY);
	q.block(v(0., WALK + 0.06, 44.12), v(90., 0.12, 0.83), WATER);
	for (x, l) in [(-30.8, 28.4), (0., 27.8), (30.8, 28.4)] {
		q.block(v(x, WALK + 0.47, 41.48), v(l, 0.94, 0.16), JADE);
		q.block(v(x, WALK + 0.98, 41.48), v(l, 0.09, 0.18), GOLD);
	}
	q.block(v(0., WALK + 0.47, 44.56), v(90., 0.94, 0.15), JADE);
	for s in [-1., 1.] {
		q.block(v(s * 44.94, WALK + 0.46, 43.), v(0.14, 0.93, 3.2), INK);
	}
	q.view("orra-wheel", v(15.24, 5.28, 26.49), v(17.41, 7.41, 28.47), 1.39);
	q.view("orra-climb", v(15.25, 8.77, 31.39), v(15.25, 13.74, 39.89), 1.25);
	q.view("orra-works", v(11.07, 4.1, 29.89), v(17.56, 7.12, 28.63), 1.21);
	// Cast spillways interrupt the parapet at the support piers.
	for j in -4..=4 {
		let p = v(9. * j as f32, WALK, 44.33);
		q.batter(p + Vec3::Y * 0.97, v(0.86, 1.94, 0.73), 0.49, INK);
		q.torus(p + Vec3::Y * 2.09, 0.53, 0.073, Quat::from_rotation_z(FRAC_PI_2), GOLD);
		q.block(p + v(0., 0.99, -0.44), v(0.26, 1.74, 0.09), JADE);
	}
	for x in [-36., -9., 9., 36.] {
		for z in [41.56, 44.34] {
			q.batter(v(x, WALK + 1.74, z), v(0.47, 3.48, 0.38), 0.63, INK);
		}
		q.section(v(x, WALK + 3.33, 43.), FRAC_PI_2, |q| {
			q.arc(Vec3::ZERO, v(1.61, 1.91, 0.47), Quat::IDENTITY, 180, 82, JADE);
			q.arc(Vec3::Z * 0.27, v(1.66, 1.94, 0.06), Quat::IDENTITY, 180, 95, GOLD);
		});
	}
	q.view("orra-high", v(-42., WALK + 1.65, 42.52), v(7., 18., 38.1), 1.18);
	q.view("orra-bearing", v(6., 16.32, 9.6), v(6., 20.82, 23.), 1.14);
}
