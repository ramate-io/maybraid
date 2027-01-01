use super::*;

pub(super) fn build(q: &mut Quarter, p: OverhangPlan) {
	q.block(v(0., -2.6, 0.), v(62., 5., 76.), basalt(0x776053));
	q.block(v(0., -0.18, 0.), v(61.7, 0.36, 75.7), Finish::MarketFlags.tint(0xb7926c));
	for s in [-1., 1.] {
		for x in [2.61, 3.03, 16.92] {
			q.block(
				v(x * s, 0.009, 0.),
				v(if x > 3. { 0.18 } else { 0.06 }, 0.02, 75.),
				if x > 3. { TEAL } else { COPPER },
			);
		}
		for i in -3..=3 {
			let a = v(s * 28.93, 0., i as f32 * 10.8);
			q.batter(a + Vec3::Y * 0.46, v(2.72, 0.92, 3.98), 0.88, NIGHT);
			q.block(a + Vec3::Y * 0.948, v(2.52, 0.103, 3.65), COPPER);
			q.trees.push(a + Vec3::Y);
		}
		for j in 0..5 {
			let z = j as f32 * 15. - 30.;
			buttress(q, p, s, z, j);
		}
		for level in 0..=TOP {
			q.section(v(0., level as f32 * H, 0.), 0., |q| deck(q, p, s, level));
		}
		// Shade fabric between the two front ribs. A broken edge at the
		// street mouth leaves space to see the towers above.
		for i in 0..3 {
			let a = v(s * 17., 10.8 + i as f32 * 0.5, 30. + i as f32 * 1.37);
			let b = v(s * 5.7, 6.7 + i as f32 * 0.54, a.z);
			q.arc_sail(
				a,
				b,
				1.4,
				1.62,
				Finish::Brocade.tint(if i == 1 { 0xbd4827 } else { 0xe8a74c }),
			);
			q.beam(a, b, 0.058, GILT);
			if i != 1 {
				q.beam(b - Vec3::Y * b.y, b + Vec3::Y * 0.51, 0.17, INK);
			}
		}
		for x in [5.7, 17.] {
			let y = if x == 5.7 { 6.7 } else { 10.8 };
			q.beam(v(s * x, y, 30.), v(s * x, y + 1., 32.74), 0.19, INK);
		}
		for z in [-15., 15.] {
			q.light(v(s * 11., 5., z), 0xffc89b, 31000., 16.);
		}
	}
	for level in 1..=TOP {
		let y = H * level as f32;
		let lot = p.link(level);
		let end = |b| ROOT - p.length(Wing::at(level, lot, b));
		span(q, y, street(lot), -end(0), end(1), false);
		if let Some(z) = p.promenade(level) {
			span(q, y, z, -ROOT, ROOT, true);
		}
	}
}

fn deck(q: &mut Quarter, p: OverhangPlan, s: f32, level: u8) {
	let x = STAIR * s;
	let bank = u8::from(s > 0.);
	if level > 0 {
		q.block(v(s * WALK, -0.27, 0.), v(4.6, 0.54, 60.), flagstone(0xc49c78));
		q.block(v(s * STAIR, -0.27, 0.), v(4.2, 0.54, 18.), BONE);
		for sign in [-1., 1.] {
			q.block(v(x, -0.27, 26.15 * sign), v(4.2, 0.54, 7.7), BONE);
			rail(q, v(s * ROOT, 0., 29.83 * sign), v(s * 26.48, 0., 29.83 * sign));
			rail(q, v(x - s * 2., 0., sign * 22.4), v(x - s * 2., 0., sign * 9.));
		}
		rail(q, v(s * 26.49, 0., -29.8), v(s * 26.49, 0., 29.8));
		for lot in 0..4 {
			let w = Wing::at(level, lot, bank);
			let clear = if p.occupied(w) {
				p.width(w) - 0.25
			} else if p.lane(level, lot) {
				2.
			} else {
				0.
			};
			for sign in [-1., 1.] {
				rail(
					q,
					v(s * 17.94, 0., street(lot) + sign * clear),
					v(s * 17.94, 0., street(lot) + sign * 7.5),
				);
			}
		}
		for sign in [-1., 1.] {
			let a = v(s * 24.72, 0., sign * 2.24);
			q.block(a + Vec3::Y * 0.43, v(2.45, 0.86, 2.45), INK);
			q.block(a + Vec3::Y * 0.87, v(2.62, 0.13, 2.62), COPPER);
			q.trees.push(q.point(a + Vec3::Y * 0.96));
		}
	}
	for sign in [-1., 1.] {
		if level == TOP {
			rail(q, v(x - 2., 0., 22.45 * sign), v(x + 2., 0., 22.45 * sign));
			continue;
		}
		// Two opposed runs per bank arrive at a shared garden landing.
		// The folded soffit carries the silhouette after individual
		// treads disappear at the circulation layer's cutoff.
		q.rot(
			v(x, H * 0.5 - 0.31, sign * 15.65),
			v(3.51, 0.24, H.hypot(13.3)),
			Quat::from_rotation_x(sign * H.atan2(13.3)),
			flagstone(0x9c7056),
		);
		q.group(Detail::Circulation, |q| {
			for j in 0..35 {
				let h = (j + 1) as f32 * H / 35.;
				q.block(
					v(x, h - 0.115, sign * (22.11 - j as f32 * 0.38)),
					v(3.56, 0.23, 0.389),
					if j % 7 == 6 { COPPER } else { flagstone(0xb78a69) },
				);
			}
		});
		for dx in [-1.7, 1.7] {
			let a = v(x + dx, 0., 22.3 * sign);
			let b = v(x + dx, H, 9. * sign);
			rail(q, a, b);
			q.beam(a - Vec3::Y * 0.167, b - Vec3::Y * 0.167, 0.37, INK);
		}
	}
}

fn span(q: &mut Quarter, y: f32, z: f32, left: f32, right: f32, open: bool) {
	let length = right - left;
	let mid = (right + left) * 0.5;
	q.block(v(mid, y - 0.247, z), v(length + 0.05, 0.49, 4.22), wood(0x854f36));
	for side in [-1., 1.] {
		let a = v(left, y, z + side * 2.01);
		let b = v(right, y, a.z);
		rail(q, a, b);
		q.beam(a - Vec3::Y * 0.45, b - Vec3::Y * 0.45, 0.54, TEAL);
		q.beam(a - Vec3::Y * 0.77, b - Vec3::Y * 0.77, 0.102, GILT);
		if open {
			// Underslung compression chord with a shallow, faceted belly.
			let knee = v(0., y - 1.88, a.z);
			for point in [a, b] {
				q.beam(point - Vec3::Y * 0.37, knee, 0.31, INK);
				for i in 1..5 {
					let k = knee.lerp(point, i as f32 / 5.);
					q.beam(k, k.with_y(y - 0.3), 0.115, COPPER);
				}
			}
		}
	}
}

fn buttress(q: &mut Quarter, p: OverhangPlan, s: f32, z: f32, j: u32) {
	let high = u8::from(s > 0.) == p.hand();
	let crest = if high { 3 } else { 1 };
	let profile = |index: u32| (1. - index.abs_diff(crest) as f32 * 0.4).max(0.);
	let tip_at = |index: u32, depth: f32| {
		let rise = profile(index);
		let (reach, lift) = if high { (11., 19.) } else { (4., 7.) };
		v(s * (12. - rise * reach), 42. + rise * lift, depth)
	};
	let tip = tip_at(j, z);
	let height = 38.;
	let base = v(s * 17., 0., z);
	q.batter(base + Vec3::Y * height * 0.5, v(2.87, height, 2.48), 0.56, NIGHT);
	q.batter(base + Vec3::Y * 3.22, v(4.1, 6.44, 3.44), 0.72, basalt(0x875f46));
	let foot = v(s * 27.33, 0., z);
	q.batter(foot + Vec3::Y * (height * 0.5), v(1.29, height, 2.44), 0.61, INK);
	for side in [-1., 1.] {
		let turn = Quat::from_rotation_z(-s * 0.074);
		let h = height - if side < 0. { 4.6 } else { 0.5 };
		q.instance(
			Form::Shard,
			base + v(-s * 1.61, 0., side * 0.64) + turn * Vec3::Y * h * 0.5,
			v(2.18, h, 1.44),
			turn,
			if side < 0. { TEAL } else { BONE },
		);
		let a = foot + Vec3::Z * side * 1.14;
		q.beam(a, a + Vec3::Y * height * 0.86, 0.12, GILT);
	}
	// A high windbreak folds over the last street. The two roofs crest
	// at opposite ends, leaving a diagonal opening above the freight lane.
	let elbow = foot.with_y(height);
	let shoulder = base.with_y(height - 1.);

	q.beam(elbow, shoulder, 0.84, COPPER);
	q.beam(elbow, tip, 0.62, NIGHT);
	q.beam(tip, shoulder, 0.38, GILT);
	if j < 4 {
		let next = tip_at(j + 1, z + 15.);
		q.beam(tip, next, 0.35, COPPER);
		q.beam(elbow, elbow + Vec3::Z * 15., 0.56, INK);
		for i in 0..5 {
			let t = (i as f32 + 0.5) / 5.;
			let a = elbow + Vec3::Z * (t * 15.);
			let b = tip.lerp(next, t);
			let dye = match i {
				0 => 0xb8301e,
				1 | 4 => 0xe68128,
				_ => {
					if high {
						0xffcb65
					} else {
						0xfbe6b4
					}
				}
			};
			// The mesh key is rise / sag. Quantize that ratio, keeping
			// both tie points exact and sharing shapes across the roof.
			let dy = b.y - a.y;
			let ratio = (dy / (2.1 + profile(j) * 2.3)).round().clamp(2., 6.);
			q.arc_sail(a, b, 2.88, dy / ratio, Finish::Sailcloth.tint(dye));
			q.beam(a, b, 0.081, GILT);
		}
	}
	// Folded exterior shields cover alternate exposed stair returns.
	if j == 1 || j == 3 {
		for side in [-1., 1.] {
			let start = foot + v(0., 6., side * 0.76);
			let end = foot + v(s * 2.28, 37.8, side * 6.51);
			let d = end - start;
			let turn = Quat::from_rotation_arc(Vec3::Y, d.normalize());
			q.instance(Form::Shard, start.midpoint(end), v(1.7, d.length(), 6.8), turn, BONE);
			q.beam(start + Vec3::X * s, end + Vec3::X * s, 0.33, COPPER);
			q.beam(end, elbow + Vec3::Z * side * 6.51, 0.6, INK);
		}
	}
	for i in 1..=TOP {
		let y = H * i as f32;
		q.block(v(19.5 * s, y - 0.61, z), v(5.54, 0.63, 1.26), INK);
		q.block(v(26.95 * s, y - 0.39, z), v(2.7, 0.86, 2.81), TEAL);
		q.block(v(27.45 * s, y - 0.71, z), v(2., 0.127, 2.87), GILT);
	}
	if j == 0 || j == 4 {
		// Lacquered fins and long cloth pendants mark the two ends.
		let sign = z.signum();
		for i in 0..3 {
			let tip = base + v(-s * (i as f32 - 1.) * 1.55, height - 4., sign * 2.46);
			let len = 10. + 3.2 * i as f32;
			q.beam(tip, tip - Vec3::Z * sign * 2.56, 0.21, COPPER);
			q.instance(
				Form::Sail(0),
				tip - Vec3::Y * len * 0.5,
				v(1.52, 0.65, len),
				Quat::from_rotation_x(FRAC_PI_2),
				Finish::Sailcloth.tint(if i == 1 { 0xe2a047 } else { 0x90302a }),
			);
			q.block(tip - Vec3::Y * len, v(1.56, 0.25, 0.18), GILT);
		}
	}
}
