//! The street turns around the settling pool. From the bowl, water would
//! pass through the tower's dark core to the rills along the median.
use super::*;

const COPING: u32 = 0xd3b78a;
const TRACK: u32 = 0x343840;
const WATER: u32 = 0x16616a;

/// Keep the small model in the office in sync with the civic landmark.
pub(super) fn tower(q: &mut Quarter, scale: f32) {
	use PalmSkin::*;
	for (skin, material) in [
		(Ribs, cast(0xe3d5b5)),
		(Warp, brass(0xd59452)),
		(Weft, alloy(0x487d76)),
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
	for y in [21.8, 22.25, 38.] {
		q.cylinder(Vec3::Y * y, collector(y / 51., 0.).0.z + 0.21, 0.24, brass(0xbb7538));
	}
}

fn settling_pool(q: &mut Quarter) {
	q.cylinder(Vec3::Y * 0.16, 4.12, 0.32, cast(LIME));
	q.cylinder(Vec3::Y * 0.34, 3.92, 0.12, brass(BRASS));
	q.cylinder(Vec3::Y * 0.41, 3.76, 0.09, Finish::Pool.tint(WATER));
	for i in 0..3 {
		let y = 0.46 + i as f32 * 0.39;
		let r = 3.44 - 0.93 * i as f32;
		q.cone(Vec3::Y * (y + 0.13), r - 0.27, r, 0.32, alloy(0x495d59));
		q.cylinder(Vec3::Y * (y + 0.29), r, 0.06, brass(COPING));
		q.cylinder(Vec3::Y * (y + 0.34), r - 0.08, 0.1, Finish::Pool.tint(WATER));
	}
	for side in [-1., 1.] {
		for i in 0..3 {
			let r = 4.76 + 0.62 * i as f32;
			let y = 0.35 + 0.31 * i as f32;
			let turn = Quat::from_rotation_y(side * 1.18) * Quat::from_rotation_x(FRAC_PI_2);
			q.arc(Vec3::Y * (y * 0.5), vec3(r, r, y), turn, 101, 88, cast(COPING));
			q.arc(Vec3::Y * y, vec3(r, r, 0.1), turn, 101, 91, wood(TEAK));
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
		bend(q, side, 0., 1.98, 0.027, alloy(0x515052));
		for sign in [-1., 1.] {
			bend(q, side, sign * 0.86, 0.18, 0.053, brass(0xb0895c));
			bend(q, side, sign * 2.53, 0.13, 0.039, glass(0x6eaaae));
		}
		for i in 0..28 {
			let z = -6. + 3.1 * i as f32;
			q.rot(
				vec3(side * 6.56, 0.04, z),
				vec3(0.12, 0.043, 0.62),
				Quat::from_rotation_y(side * 0.55),
				if i % 3 == 0 { glow(0xffc471) } else { brass(BRASS) },
			);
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
				let head = p + vec3(-side * 0.6, 4.3, 0.);
				q.batter(p + Vec3::Y * 0.36, vec3(0.52, 0.72, 0.62), 0.7, cast(0x756355));
				q.beam(p, head, 0.14, alloy(INK));
				q.beam(head - Vec3::Y * 2., head + Vec3::Z * 0.87, 0.083, brass(BRASS));
				q.block(head, vec3(0.22, 0.14, 2.33), alloy(INK));
				q.block(head - Vec3::Y * 0.09, vec3(0.13, 0.057, 2.04), glow(0xffce85));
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
				q.trees.push(a + Vec3::Y * 0.417);
				for j in 0..8 {
					let p = a + vec3(j as f32 * 0.58 - 2.03, 0.56, 0.45 * (2.1 * j as f32).sin());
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
		q.trees.push(p + Vec3::Y * 0.74);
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
