//! The street turns around the settling pool. From the bowl, water would
//! pass through the tower's dark core to the rills along the median.
use super::*;

const COPING: u32 = 0xe3cc9d;
const TRACK: u32 = 0x797789;
const WATER: u32 = 0x158180;

/// Keep the small model in the office in sync with the civic landmark.
pub(super) fn tower(q: &mut Quarter, scale: f32) {
	use PalmSkin::*;
	for (skin, material) in [
		(Ribs, cast(0xffedcd)),
		(Runoff, alloy(0x237779)),
		(Warp, brass(0xd59452)),
		(Weft, alloy(0x217c80)),
		(Basin, alloy(0x784432)),
		(Rim, cast(CHALK)),
		(Gutter, brass(0xf4b95b)),
	] {
		q.instance(Form::Palm(skin), Vec3::ZERO, Vec3::splat(scale), Quat::IDENTITY, material);
	}
	// The curtain wall steps in behind the feet. The uppermost floors
	// terminate below the lip so the sky shows through the basket.
	for i in 0..10 {
		let y = 4. + 3.4 * i as f32;
		let radius = |y: f32| collector(y / 51., 0.).0.z - 0.69;
		let r = radius(y);
		let end = radius(y + 3.4);
		q.cone(
			Vec3::Y * (y + 1.7) * scale,
			r * scale,
			end * scale,
			3.4 * scale,
			Finish::CollectorPane.tint(if i % 3 == 0 { 0x214854 } else { 0x173745 }),
		);
		q.cylinder(Vec3::Y * y * scale, (r + 0.22) * scale, 0.41 * scale, alloy(0x332c2c));
		q.cylinder(Vec3::Y * (y + 0.18) * scale, (r + 0.25) * scale, 0.07 * scale, brass(BRASS));
	}
	q.cone(
		Vec3::Y * 2. * scale,
		6. * scale,
		6.9 * scale,
		4. * scale,
		Finish::CollectorPane.tint(INK),
	);
	// Each gallery collects runoff. Only the thin edge of the channel
	// is luminous, leaving the walking surface in oxidised bronze.
	for (y, r) in [(20.7, 8.25), (22.2, 9.62), (23.6, 10.4)] {
		q.cone(Vec3::Y * y * scale, 7.1 * scale, r * scale, 0.74 * scale, alloy(OCEAN));
		q.cylinder(Vec3::Y * (y + 0.37) * scale, r * scale, 0.19 * scale, brass(BRASS));
		q.cylinder(Vec3::Y * (y + 0.48) * scale, (r - 0.19) * scale, 0.12 * scale, alloy(SHADE));
		if scale >= 1. {
			q.torus(Vec3::Y * (y + 0.52), r - 0.22, 0.044, Quat::IDENTITY, glow(0x589c93));
		}
	}
	if scale < 1. {
		return;
	}
	q.cylinder(Vec3::Y * 3.89, 10.4, 0.42, wood(TEAK));
	q.cylinder(Vec3::Y * 4.04, 10.6, 0.16, brass(BRASS));
	for i in 0..16 {
		let a = TAU * i as f32 / 16.;
		q.section(Vec3::ZERO, a, |q| {
			q.block(vec3(0., 1.91, 6.42), vec3(0.18, 3.82, 0.85), brass(BRASS));
			q.block(vec3(0., 3.642, 8.), vec3(0.08, 0.11, 4.3), glow(0xffcf8c));
			q.batter(vec3(3.12, 0.4, 15.49), vec3(1.83, 0.81, 2.04), 0.93, basalt(0x484046));
			q.block(vec3(3.12, 0.82, 15.49), vec3(1.8, 0.1, 1.94), brass(BRASS));
		});
	}
}

// Two old stone cheeks carry the bronze pivots of a water clock.
// Keep the slot between the stepped seats open from both approaches.
fn water_clock(q: &mut Quarter) {
	let hub = vec3(0., 4.76, -0.54);
	let axis = Quat::from_rotation_x(FRAC_PI_2);
	q.torus(hub, 2.78, 0.115, axis, brass(BRASS));
	q.torus(hub, 2.52, 0.043, axis, glow(0x74cbbb));
	q.arc(hub, vec3(2.91, 2.91, 0.28), Quat::from_rotation_z(PI), 114, 88, alloy(OCEAN));
	for i in -6..=6 {
		let turn = Quat::from_rotation_z(i as f32 * PI / 12.);
		let long = i % 3 == 0;
		q.rot(
			hub + turn * Vec3::Y * 2.79,
			vec3(0.078, if long { 0.58 } else { 0.3 }, 0.16),
			turn,
			brass(0xf6c056),
		);
	}
	for sign in [-1., 1.] {
		let root = vec3(sign * 3.91, 0., hub.z);
		q.batter(root + Vec3::Y * 0.55, vec3(1.08, 1.1, 1.72), 0.8, basalt(INK));
		q.batter(root + Vec3::Y * 2.84, vec3(0.92, 3.68, 1.18), 0.55, cast(CHALK));
		q.block(root + vec3(0., 2.86, 0.49), vec3(0.28, 3.72, 0.25), alloy(OCEAN));
		q.block(root + vec3(0., 2.86, 0.63), vec3(0.045, 3.72, 0.04), brass(BRASS));
		q.cone(root + Vec3::Y * 4.6, 0.51, 0.69, 0.39, alloy(INK));
		q.cylinder(root + Vec3::Y * 4.81, 0.7, 0.086, brass(BRASS));
		q.beam(hub + Vec3::X * (sign * 2.79), hub + Vec3::X * (sign * 4.44), 0.21, brass(BRASS));
		q.rot(
			root + Vec3::Y * 5.17,
			Vec3::splat(0.54),
			Quat::from_rotation_z(PI * 0.25),
			alloy(OCEAN),
		);
		q.rot(
			root + vec3(0., 5.17, 0.28),
			vec3(0.31, 0.31, 0.04),
			Quat::from_rotation_z(PI * 0.25),
			brass(BRASS),
		);
	}
	// The vertical needle ends above the mouth of the highest bowl.
	q.beam(hub + Vec3::Y * 2.79, hub - Vec3::Y * 0.34, 0.055, brass(BRASS));
	for (r, z, finish) in
		[(0.71, 0., brass(BRASS)), (0.59, 0.03, alloy(INK)), (0.37, 0.06, glow(0x8ad1c4))]
	{
		q.rot(hub + Vec3::Z * z, vec3(r, r, 0.16), Quat::from_rotation_z(PI * 0.25), finish);
	}
	// The small spillway bridges the gap down to the upper pool.
	for i in -2..=2 {
		let x = i as f32 * 0.16;
		q.cylinder(vec3(x, 1.78, hub.z), 0.037, 0.36, Finish::Pool.tint(0x89ccbf));
	}
}

fn settling_pool(q: &mut Quarter) {
	water_clock(q);
	q.cylinder(Vec3::Y * 0.16, 4.12, 0.32, cast(LIME));
	q.cylinder(Vec3::Y * 0.34, 3.92, 0.12, brass(BRASS));
	q.cylinder(Vec3::Y * 0.41, 3.76, 0.09, Finish::Pool.tint(WATER));
	for i in 0..3 {
		let y = 0.46 + i as f32 * 0.39;
		let r = 3.44 - 0.93 * i as f32;
		q.cone(Vec3::Y * (y + 0.13), r - 0.27, r, 0.32, alloy(0x184c58));
		q.cylinder(Vec3::Y * (y + 0.29), r, 0.06, brass(BRASS));
		q.cylinder(Vec3::Y * (y + 0.34), r - 0.08, 0.1, Finish::Pool.tint(WATER));
	}
	for side in [-1., 1.] {
		for i in 0..3 {
			let r = 4.76 + 0.62 * i as f32;
			let y = 0.35 + 0.31 * i as f32;
			let turn = Quat::from_rotation_y(side * 1.18) * Quat::from_rotation_x(FRAC_PI_2);
			q.arc(Vec3::Y * (y * 0.5), vec3(r, r, y), turn, 101, 88, cast(COPING));
			q.arc(Vec3::Y * y, vec3(r, r, 0.1), turn, 101, 91, alloy(0x32585c));
			if i == 2 {
				q.arc(
					Vec3::Y * 0.69,
					vec3(r + 0.025, r + 0.025, 0.055),
					turn,
					101,
					98,
					brass(BRASS),
				);
				q.arc(Vec3::Y * 0.18, vec3(r + 0.08, r + 0.08, 0.36), turn, 101, 96, basalt(INK));
			}
		}
	}
}

// Both guideways are tangent to a ten metre turn. All offsets share
// a centre so the strips meet the straight sections on either side.
fn bend(q: &mut Quarter, side: f32, offset: f32, width: f32, y: f32, c: u32) {
	let radius = 10. - offset + width * 0.5;
	let x = side * (15. - radius + 0.5 * width);
	q.block(vec3(x, y, 37.), vec3(width, 0.044, 90.), c);
	let turn = Quat::from_rotation_y(-side * 0.75 * PI) * Quat::from_rotation_x(FRAC_PI_2);
	q.arc(
		vec3(15. * side, y, -8.),
		vec3(radius, radius, 0.044),
		turn,
		90,
		((1. - width / radius) * 100.).round().clamp(1., 99.) as u8,
		c,
	);
	q.block(vec3(side * 48.5, y, -8. - radius + 0.5 * width), vec3(67., 0.044, width), c);
}

pub(super) fn boulevard(q: &mut Quarter) {
	q.section(vec3(0., 0., -44.), 0.58, |q| tower(q, 1.));
	q.section(vec3(0., 0., -20.), 0., settling_pool);
	for side in [-1., 1.] {
		bend(q, side, 0., 5.72, 0.004, cast(TRACK));
		// Flush mineral tracks with a slim conducting seam. The same
		// centreline carries through each of the two ninety-degree bends.
		bend(q, side, 0., 0.46, 0.032, alloy(0x275462));
		bend(q, side, 0., 0.13, 0.057, brass(BRASS));
		for sign in [-1., 1.] {
			bend(q, side, sign * 2.48, 0.48, 0.029, cast(0x92968a));
			bend(q, side, sign * 2.48, 0.12, 0.056, brass(0xad885e));
		}
		for i in 0..9 {
			let z = -4. + 9.7 * i as f32;
			let p = vec3(side * 9.42, 0., z);
			if i % 3 != 1 {
				q.trees.push(p + Vec3::Y * 0.51);
				q.cone(p + Vec3::Y * 0.23, 1.04, 1.22, 0.5, cast(0xb9997d));
				q.cylinder(p + Vec3::Y * 0.5, 1.23, 0.085, brass(BRASS));
				q.cylinder(p + Vec3::Y * 0.54, 1.02, 0.04, matte(0x393626));
			} else {
				// One shaded waiting bench in each break in the palms.
				let end = p + Vec3::Y * 4.24;
				q.batter(p + Vec3::Y * 0.56, vec3(0.62, 1.12, 0.62), 0.73, basalt(INK));
				q.beam(p, end, 0.135, alloy(INK));
				q.cylinder(end, 0.36, 0.13, brass(BRASS));
				q.torus(end - Vec3::Y * 0.24, 0.51, 0.036, Quat::IDENTITY, glow(0xffce85));
				let foot = p + Vec3::X * side * 1.14;
				q.batter(foot + Vec3::Y * 0.19, vec3(0.94, 0.38, 4.65), 0.79, cast(LIME));
				q.block(foot + Vec3::Y * 0.43, vec3(0.88, 0.12, 4.69), wood(TEAK));
				let far = end + Vec3::X * side * 3.29 + Vec3::Y * 0.62;
				q.beam(far - Vec3::Y * 4.86, far, 0.14, brass(BRASS));
				for at in [end, far] {
					q.beam(at - Vec3::Z * 2.89, at + Vec3::Z * 2.89, 0.12, brass(BRASS));
				}
				for k in -2..=2 {
					let shift = Vec3::Z * k as f32 * 1.13;
					q.arc_sail(
						end + shift,
						far + shift,
						1.12,
						0.93,
						linen(if k == 0 { GUAVA } else { 0xeac078 }),
					);
				}
			}
		}
	}
	// At the cross street the planted aprons frame the platform.
	for side in [-1., 1.] {
		for x in [16., 23., 30., 37., 44., 51.] {
			for z in [-12., -24.] {
				let a = vec3(side * x, 0., z);
				q.batter(a + Vec3::Y * 0.19, vec3(5.53, 0.38, 2.41), 0.94, cast(COPING));
				q.block(a + Vec3::Y * 0.385, vec3(5.01, 0.055, 1.72), matte(0x383d33));
				let offset = if x == 23. || x == 44. { -1.15 } else { 0.59 * side };
				if x != 30. && x != 51. {
					q.trees.push(a + vec3(offset, 0.417, 0.));
				}
				if offset < -1. {
					q.trees.push(a + vec3(1.27, 0.417, -0.44));
				}
				for j in 0..6 {
					let p = a + vec3(j as f32 * 0.79 - 1.975, 0.56, 0.45 * (2.1 * j as f32).sin());
					q.foliage(
						p,
						vec3(0.55, 0.28, 0.55),
						Quat::IDENTITY,
						if j % 2 == 0 { 0x557a47 } else { 0x3a6939 },
					);
				}
			}
		}
	}
	for i in 0..8 {
		let z = -3. + 10.9 * i as f32;
		q.batter(Vec3::Z * z + Vec3::Y * 0.14, vec3(3.56, 0.28, 8.52), 0.96, cast(COPING));
		q.block(Vec3::Z * z + Vec3::Y * 0.27, vec3(2.94, 0.1, 7.82), Finish::Pool.tint(WATER));
		let p = vec3(if i % 2 == 0 { 0.46 } else { -0.46 }, 0., z - 1.);
		if i != 0 {
			q.trees.push(p + Vec3::Y * 0.74);
		}
		q.cone(p + Vec3::Y * 0.49, 0.73, 0.91, 0.51, alloy(0x866040));
		for j in 0..11 {
			let a = j as f32 * 2.4;
			let (s, c) = a.sin_cos();
			q.foliage(
				p + vec3(0.59 * s, 0.71, 0.59 * c),
				vec3(0.26, 0.24, 0.54),
				Quat::from_rotation_y(a),
				if j % 3 == 0 { 0x8c9a42 } else { FERN },
			);
		}
	}
}
