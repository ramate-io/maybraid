//! An open-air waiting court beside the approach bridge. All heights
//! are measured down from the quay. The centre is below street level.
use super::*;

pub(super) const X: f32 = 28.;
pub(super) const Z: f32 = 49.5;
pub(super) const LOW: f32 = -3.24;
const STONE: u32 = marble(0xfbf4df);
const LAWN: u32 = matte(0x628246);

fn ring(
	q: &mut Quarter,
	yaw: f32,
	angle: u16,
	outer: f32,
	inner: f32,
	top: f32,
	depth: f32,
	mat: u32,
) {
	let turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(FRAC_PI_2);
	q.arc(
		v(0., top - depth * 0.5, 0.),
		v(outer, outer, depth),
		turn,
		angle,
		(100. * inner / outer).floor() as u8,
		mat,
	);
}

pub(super) fn build(q: &mut Quarter) {
	q.section(v(X, 0., Z), 0., |q| {
		// The short footbridge lets travellers turn into the park before
		// customs, then leave directly onto the quay.
		q.block(v(-18.45, -0.61, 0.), v(5.16, 1.22, 6.), ashlar(0xb98a67));
		q.block(v(0., -7., -16.7), v(6., 14., 1.6), basalt(0xa79983));
		q.block(v(-18.45, 0.004, 0.), v(5.16, 0.026, 6.), flagstone(0xac825d));
		q.block(v(0., 0.004, -16.7), v(6., 0.026, 1.6), flagstone(0xac825d));
		for s in [-1., 1.] {
			apron::rail(q, v(-21.24, 0., s * 2.94), v(-16.13, 0., s * 2.94));
			apron::rail(q, v(s * 2.94, 0., -17.5), v(s * 2.94, 0., -16.2));
		}
		q.cylinder(v(0., (LOW - 14.) * 0.5, 0.), 16.44, 14. + LOW, flagstone(0xb6a68f));
		// Two half rings share the same template. Keep both approaches clear.
		for yaw in [0., PI] {
			ring(q, yaw, 180, 16.47, 14.5, -0.003, -LOW, STONE);
		}
		for (yaw, degrees) in [(PI * 0.25, 248), (PI * 1.25, 68)] {
			ring(q, yaw, degrees, 16.49, 16.12, 0.82, 0.82, TEAL);
			ring(q, yaw, degrees, 16.5, 16.09, 1.02, 0.2, COPPER);
		}
		for s in [-1., 1.] {
			let yaw = s * FRAC_PI_2;
			for i in 0..6 {
				let r = 5. + 1.6 * i as f32;
				let y = LOW + 0.54 * (i + 1) as f32;
				// Seat, planted back and a brass reveal below the lip.
				ring(q, yaw, 160, r + 1.64, r, y, y - LOW, STONE);
				ring(q, yaw, 160, r + 0.58, r - 0.035, y + 0.047, 0.093, wood(0xaa6943));
				ring(q, yaw, 160, r + 0.16, r - 0.041, y - 0.14, 0.067, COPPER);
				for side in [-1., 1.] {
					ring(q, yaw + side * 0.68, 34, r + 1.49, r + 0.82, y + 0.069, 0.081, LAWN);
				}
			}
			// Aisles have three short treads for each seating level.
			let axis = if s < 0. { PI } else { 0. };
			for i in 0..18 {
				let y = LOW + (i + 1) as f32 * 0.18;
				let r = 5. + i as f32 * (1.6 / 3.);
				ring(q, axis, 20, r + 0.55, r, y, y - LOW, flagstone(0xdacab0));
			}
			for i in 0..6 {
				let a = yaw + (i as f32 - 2.5) * 0.46;
				let p = v(a.sin() * 14.01, 0., a.cos() * 14.01);
				q.cylinder(p + Vec3::Y * 0.19, 0.89, 0.38, STONE);
				q.cylinder(p + Vec3::Y * 0.401, 0.77, 0.049, LAWN);
				q.trees.push(q.point(p + Vec3::Y * 0.42));
			}
		}
		// Water stays inside a broad level apron at the foot of the steps.
		q.cylinder(Vec3::Y * (LOW + 0.15), 2.77, 0.3, STONE);
		q.cylinder(Vec3::Y * (LOW + 0.302), 2.49, 0.03, Finish::Pool.tint(0x367e79));
		q.cylinder(Vec3::Y * (LOW + 0.45), 0.72, 0.3, COPPER);
		q.ball(Vec3::Y * (LOW + 0.63), v(0.48, 0.12, 0.48), LAMP);
		q.view("meridian-garden", v(-8., 16.2, 17.2), v(0., -1., 0.), 1.18);
		q.view("meridian-wait", v(1.12, 1.69, 15.27), v(0., 1.4, -6.), 1.4);
		q.view("meridian-bench", v(-7.9, -0.76, 0.), v(2., -1., -5.), 1.29);
		q.view("meridian-terrace", v(-4.1, 1.65, 14.68), v(-0.8, -0.62, -0.8), 1.32);
		q.view("meridian-bowl", v(0.1, 31., 2.), v(0., -1.2, 0.), 1.16);
		q.view("meridian-grove", v(-3.66, LOW + 1.64, 0.), v(5., 0.29, -3.2), 1.34);
	});
}
