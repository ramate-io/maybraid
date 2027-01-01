//! The two dipping troughs leave a clear central aisle. A pair of uneven
//! combs holds wet silk low over each trough and a sunshade over the aisle.
use super::*;

pub(super) fn build(q: &mut Quarter) {
	q.view("loom-yard", vec3(-12.4, 2.85, -10.8), vec3(-1.8, 4.83, -0.4), 1.12);
	q.view("loom-winch", vec3(-9.7, 1.53, -4.37), vec3(-5.4, 2.21, -6.7), 1.17);
	q.view("loom-aisle", vec3(0.4, 1.65, -12.1), vec3(-0.8, 3.18, 1.6), 1.19);
	for (x, pigment) in [(-4.2_f32, MADDER), (4.2, INDIGO)] {
		q.section(vec3(x, 0., 0.), 0., |q| {
			q.batter(Vec3::Y * 0.22, vec3(3.68, 0.44, 14.12), 0.91, basalt(INK));
			q.batter(Vec3::Y * 0.5, vec3(3.37, 0.13, 13.55), 0.98, cast(BONE));
			q.block(Vec3::Y * 0.58, vec3(2.86, 0.04, 12.96), Finish::Pool.tint(pigment));
			for sign in [-1., 1.] {
				let rim = vec3(1.48 * sign, 0.62, 0.);
				q.block(rim, vec3(0.09, 0.12, 13.12), brass(GILT));
				for i in -4..=4 {
					let z = i as f32 * 1.4;
					q.block(
						rim + vec3(0.18 * sign, -0.24, z),
						vec3(0.28, 0.05, 0.38),
						alloy(SHADE),
					);
				}
			}
		});
	}
	// The end rails and pigment borders follow the very same drape as the
	// suspended avenue runners. Each rod meets its post at the exact corner.
	for (x, y, rise, width, pigment) in [
		(-4.2, 8.3, 6.4, 2.54, MADDER),
		(0., 10.5, 4.7, 4.45, JADE),
		(4.2, 7.6, 5.86, 2.54, INDIGO),
	] {
		let origin = vec3(-7.5, y, 0.);
		let size = vec3(15., rise, width);
		let anchor = vec3(x, 0., 0.);
		if x != 0. {
			let outside = if x < 0. { 0. } else { 1. };
			for u in [0., 1.] {
				let p = origin + size * Drape::Runner.point(u, outside);
				// Quarter turn from the bolt's frame into the yard.
				winch(q, x.signum(), anchor + vec3(p.z, p.y, -p.x));
			}
		}
		q.section(anchor, FRAC_PI_2, |q| {
			runner(q, origin, size, pigment);
			for u in [0., 1.] {
				let at = |v| origin + size * Drape::Runner.point(u, v);
				// The unloaded mast is thin enough to be mistaken for trim.
				// Keep both feet and the roller whenever the cloth is visible.
				q.group(Detail::Structure, |q| {
					q.beam(at(0.), at(1.), 0.14, alloy(INK));
					for v in [0., 1.] {
						let p = at(v);
						let foot = vec3(p.x, 0., p.z);
						q.batter(foot + Vec3::Y * 0.45, vec3(0.75, 0.9, 0.64), 0.62, basalt(INK));
						q.beam(foot, p, 0.21, alloy(SHADE));
					}
				});
				for v in [0., 1.] {
					let p = at(v);
					let foot = vec3(p.x, 0., p.z);
					q.beam(foot + Vec3::Z * 0.11, p + Vec3::Z * 0.11, 0.045, brass(GILT));
					q.cylinder(p, 0.2, 0.36, brass(GILT));
					q.cone(p + Vec3::Y * 0.73, 0.17, 0.016, 1.1, cast(BONE));
				}
			}
		});
	}
}

// The winding wheel sits on the dry side. A pair of inclined cheeks
// carries the axle and the narrow return cable to the upper roller.
fn winch(q: &mut Quarter, side: f32, top: Vec3) {
	let post = vec3(top.x, 0., top.z);
	let hub = post + vec3(side * 0.76, 1.58, 0.);
	let axis = Vec3::X * side;
	let turn = Quat::from_rotation_z(FRAC_PI_2);
	q.batter(post + axis * 0.45 + Vec3::Y * 0.19, vec3(1.87, 0.38, 2.84), 0.84, basalt(INK));
	q.beam(hub - axis * 0.91, hub + axis * 0.23, 0.27, alloy(SHADE));
	q.torus(hub, 0.98, 0.114, turn, alloy(0xa75635));
	q.torus(hub + axis * 0.05, 0.74, 0.032, turn, brass(GILT));
	for sign in [-1., 1.] {
		let toe = post + axis * 0.32 + Vec3::Z * sign * 1.03;
		q.beam(toe, hub - axis * 0.4, 0.34, cast(BONE));
		q.beam(toe, top - Vec3::Y * 1.4, 0.11, alloy(SHADE));
		q.beam(hub + Vec3::Z * sign * 0.95, top + Vec3::Z * sign * 0.11, 0.04, brass(GILT));
	}
	for i in 0..5 {
		let r = Quat::from_rotation_x(TAU * i as f32 / 5.) * Vec3::Y;
		q.beam(hub, hub + r * 0.98, 0.085, brass(BRASS));
	}
	q.torus(hub + axis * 0.14, 0.16, 0.065, turn, brass(GILT));
}
