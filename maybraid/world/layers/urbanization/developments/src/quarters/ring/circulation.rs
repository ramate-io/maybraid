use super::*;
const WIDTH: f32 = 14.;
const RUN: f32 = 3.;
pub(super) const RISE: f32 = H / 25.;

pub(super) fn rail(q: &mut Quarter, a: Vec3, b: Vec3) {
	let count = (a.distance(b) / 2.1).ceil().max(1.) as usize;
	for j in 0..=count {
		let p = a.lerp(b, j as f32 / count as f32);
		q.beam(p, p + Vec3::Y * 1.06, 0.074, BRONZE);
	}
	q.beam(a + Vec3::Y * 1.06, b + Vec3::Y * 1.06, 0.109, GOLD);
	q.beam(a + Vec3::Y * 0.31, b + Vec3::Y * 0.31, 0.225, DARK);
}
fn guard(q: &mut Quarter, a: f32, b: f32, r: f32, y: f32) {
	if b <= a {
		return;
	}
	let span = (b - a).round() as u16;
	let mid = (a + b) * 0.5;
	arc(q, mid, span, r, 98, y + 0.54, 0.64, DARK);
	arc(q, mid, span, r, 99, y + 1.08, 0.106, GOLD);
	let n = ((b - a) * r.to_radians() / 2.2).ceil() as usize;
	for i in 0..=n {
		let p = ray(a + (b - a) * i as f32 / n as f32, r * 0.994, y);
		q.beam(p, p + 1.04 * Vec3::Y, 0.093, BRONZE);
	}
}

pub(super) fn build(q: &mut Quarter, plan: RingPlan) {
	// Two gear-like rows of paving pick out the well and the thresholds.
	circle(q, 7., 93, 0.042, 0.05, tessera(0x205862));
	circle(q, 6.46, 98, 0.043, 0.05, GOLD);
	circle(q, 13.47, 98, 0.04, 0.05, JADE);
	for i in 0..4 {
		let pos = ray(45. + 90. * i as f32, 11.11, 3.37);
		q.light(pos, 0xffb86a, 23000., 12.);
	}
	for level in 0..=3 {
		let y = level as f32 * H;
		if level > 0 {
			circle(q, 24., 87, y, 0.41, BONE);
			circle(q, 24.18, 98, y - 0.16, 0.31, DARK);
			circle(q, 24.21, 99, y - 0.33, 0.063, GOLD);
			guard(q, -90., 90., 23.93, y);
			guard(q, 90., 270., 23.93, y);
			for i in 0..20 {
				let a = i as f32 * 18.;
				if !plan.gap(level, i) {
					arc(q, a, 18, WIDTH, 71, y, 0.42, SAND);
					arc(q, a, 18, 10.02, 96, y - 0.11, 0.52, DARK);
					arc(q, a, 18, 10., 96, y - 0.39, 0.067, GOLD);
				}
				if i % 5 != 0 || level == 3 {
					arc(q, a, 18, 21., 66, y - 0.007, 0.36, BONE);
				} else {
					// Through wells align vertically above the four loading streets.
					if !plan.gap(level, i) {
						guard(q, a - 9., a + 9., 13.92, y);
					}
					guard(q, a - 9., a + 9., 21.17, y);
					for edge in [a - 9., a + 9.] {
						let start = if plan.gap(level, i) { 10. } else { 13.94 };
						rail(q, ray(edge, start, y), ray(edge, 21., y));
					}
				}
			}
			// Guard the inner walk except at the stair landings and bridges.
			for s in [-1., 1.] {
				let shift = if s > 0. { 0. } else { 180. };
				let bridge = plan.bridge(level);
				let (lo, hi) = bridge.map_or((0., 0.), |d| (d - 8., d + 8.));
				let (a, b) = if s > 0. { (-26., 26.) } else { (-40., 40.) };
				guard(q, shift + a, shift + lo, 10.12, y);
				guard(q, shift + hi, shift + b, 10.12, y);
				if plan.gap(level, if s > 0. { 5 } else { 15 }) {
					guard(
						q,
						if s > 0. { 45. } else { -120. },
						if s > 0. { 81. } else { -99. },
						10.12,
						y,
					);
					guard(
						q,
						if s > 0. { 99. } else { -81. },
						if s > 0. { 120. } else { -45. },
						10.12,
						y,
					);
				} else {
					guard(
						q,
						if s > 0. { 45. } else { -120. },
						if s > 0. { 120. } else { -45. },
						10.12,
						y,
					);
				}
			}
		}
		for s in [-1., 1.] {
			// Keep the two landings clear of the next run. At roof level
			// the front landing becomes a viewing balcony.
			for (a, b) in [(26., 45.), (120., 140.)] {
				arc(q, (a + b) * 0.5 * s, (b - a) as u16, 10., 72, y, 0.41, BONE);
				if level > 0 {
					guard(q, if s > 0. { a } else { -b }, if s > 0. { b } else { -a }, 7.38, y);
					let edge = if a == 26. { 26. } else { 140. };
					rail(q, ray(edge * s, 7.31, y), ray(edge * s, 9.98, y));
					if level == 3 && a == 26. {
						rail(q, ray(45. * s, 7.31, y), ray(45. * s, 9.98, y));
					}
				}
			}
			if level < 3 {
				stairs(q, y, s);
			}
		}
		if let Some(deg) = plan.bridge(level) {
			q.section(Vec3::Y * y, deg.to_radians(), |q| bridge(q, level == plan.main()));
		}
	}
	let l = plan.main();
	let a = plan.bridge(l).unwrap();
	q.view(
		"ring-span",
		ray(a, 9.31, H * l as f32 + 1.62),
		ray(a + 180., 12., H * l as f32 + 2.34),
		1.4,
	);
	let side = if plan.gap(1, 15) { -1. } else { 1. };
	q.view("ring-well", ray(69. * side, 12.21, H + 1.62), ray(91. * side, 16.8, 3.94), 1.31);
}
const JADE: u32 = glaze(0x226062);

fn stairs(q: &mut Quarter, y: f32, s: f32) {
	for i in 0..25 {
		let a = (46.5 + i as f32 * RUN) * s;
		let h = y + (i + 1) as f32 * RISE;
		arc(q, a, 3, 9.96, 73, h, 0.32, if i % 5 == 4 { BONE } else { flagstone(0xad805e) });
		arc(q, a, 3, 7.63, 95, h + 0.021, 0.36, BRONZE);
	}
	for i in 0..5 {
		let a = 45. + i as f32 * 15.;
		let p = |a: f32, r: f32| ray(s * a, r, y + (a - 45.) * 0.06);
		for r in [7.45, 9.77] {
			rail(q, p(a, r), p(a + 15., r));
			q.beam(p(a, r) - Vec3::Y * 0.17, p(a + 15., r) - Vec3::Y * 0.17, 0.28, DARK);
		}
	}
}
fn bridge(q: &mut Quarter, wide: bool) {
	// Keep a clear central path through the suspended display gallery.
	let r = if wide { 3.85 } else { 1.42 };
	q.block(v(0., -0.19, 0.), v(r * 2., 0.38, 5.92), wood(0x82482c));
	for s in [-1., 1.] {
		q.block(v(0., -0.2, 6.52 * s), v(2.84, 0.39, 7.12), wood(0x854934));
		for x in [-1., 1.] {
			q.block(v(1.34 * x, -0.405, 6.5 * s), v(0.18, 0.24, 7.09), DARK);
			q.block(v(1.34 * x, -0.534, 6.5 * s), v(0.081, 0.043, 7.09), GOLD);
			let end = v(r * x, 0., 2.96 * s);
			let joint = v(1.42 * x, 0., 2.96 * s);
			rail(q, joint, v(1.42 * x, 0., 10. * s));
			if wide {
				rail(q, joint, end);
				q.block(v(2.93 * x, 0.45, 1.9 * s), v(1., 0.9, 1.), PATINA);
				q.cone(v(2.93 * x, 1.26, 1.9 * s), 0.31, 0.48, 0.74, JADE);
				q.cone(v(2.93 * x, 1.79, 1.9 * s), 0.48, 0.18, 0.33, GOLD);
				q.beam(end - Vec3::Y * 0.5, end.with_y(19.4) - Vec3::Y * q.origin.y, 0.096, BRONZE);
			}
			q.block(v(1.03 * x, 0.017, s * 5.), v(0.09, 0.034, 10.), GOLD);
		}
		rail(q, v(r * s, 0., -2.96), v(r * s, 0., 2.96));
		q.block(v(r * s, -0.16, 0.), v(0.23, 0.58, 6.14), DARK);
	}

	// A low, faceted lantern gives the market floor a landmark of its own.
	if wide {
		q.cylinder(v(0., -0.42, 0.), 2.69, 0.15, DARK);
		circle(q, 2.68, 97, -0.482, 0.09, GOLD);
		circle(q, 2.41, 98, -0.488, 0.055, BRONZE);
		for i in 0..16 {
			q.section(Vec3::ZERO, (i as f32) * PI / 8., |q| {
				q.instance(
					Form::Shard,
					v(0., -0.525, 1.74),
					v(0.31, 1.28, 0.124),
					Quat::from_rotation_x(FRAC_PI_2),
					if i % 2 == 0 { GOLD } else { PATINA },
				);
			});
		}
		q.cone(v(0., -0.584, 0.), 0.87, 1.28, 0.22, BRONZE);
		q.ball(v(0., -0.686, 0.), v(0.88, 0.35, 0.88), LIGHT);
	}
}
