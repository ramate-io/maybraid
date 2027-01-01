use super::*;

fn nose(q: &mut Quarter, l: f32, r: f32, y: f32, h: f32, inner: u8, m: u32) {
	q.arc(v(0., y, l), v(r, r, h), Quat::from_rotation_x(FRAC_PI_2), 180, inner, m);
}

pub(super) fn build(q: &mut Quarter, p: OverhangPlan, w: Wing) {
	let (r, l) = (p.width(w), p.length(w));
	let through = p.crossing(w);
	let job = p.job(w);
	let color = match job {
		Use::Foundry | Use::Dispatch => RUST,
		Use::Nursery | Use::Dining => TEAL,
		Use::Archive => NIGHT,
		_ => BONE,
	};
	let pale = if color == BONE { Finish::Nacre.tint(0xe7ce99) } else { color };
	let shade = Finish::Window.tint(0x183a42);
	let floor =
		if w.level() == 0 { Finish::Pavers.tint(0xc08963) } else { Finish::Cast.tint(0xc4a580) };
	// The lower lip folds up around the lookout. Stop the roof short of
	// the next inhabited storey to keep a deep shadow line between them.
	let y = if w.level() == 0 { 0.032 } else { 0. };
	q.block(v(0., y - 0.26, l * 0.5), v(r * 2., 0.52, l + 0.032), floor);
	q.block(v(0., 4.84, l * 0.5), v(r * 2. + 0.54, 0.44, l + 0.26), INK);
	q.block(v(0., 5.17, l * 0.5), v(2. * r + 0.2, 0.26, l + 0.2), pale);
	if !through {
		// The very small central opening of the radial mesh falls inside
		// the straight deck overlap.
		nose(q, l, r, y - 0.263, 0.52, 1, floor);
		q.block(v(0., y - 0.26, l), v(0.2, 0.515, 0.25), floor);
		nose(q, l, r + 0.27, 4.84, 0.44, 1, INK);
		nose(q, l, r + 0.1, 5.17, 0.26, 1, pale);
		nose(q, l, r + 0.09, 0.24, 1.45, 90, pale);
		nose(q, l, r + 0.18, 1.023, 0.128, 92, GILT);
		nose(q, l, r - 0.06, 3.97, 1.38, 94, shade);
		nose(q, l, r + 0.32, 4.35, 0.59, 92, pale);
		nose(q, l, r + 0.48, 4.08, 0.085, 91, COPPER);
		for j in -3..=3 {
			let a = j as f32 * PI / 8.;
			let pos = v(a.sin() * (r - 0.26), 2.25, l + a.cos() * (r - 0.26));
			q.rot(pos, v(0.115, 2.6, 0.36), Quat::from_rotation_y(a), INK);
		}
		q.group(Detail::Facade, |q| {
			// A crescent visor shields one side of the open reading room.
			let angle = if w.bank() == 0 { 0.82 } else { -0.82 };
			for (i, mat) in [COPPER, pale, INK].into_iter().enumerate() {
				q.arc(
					v(0., 3.82 - 0.235 * i as f32, l),
					v(r + 0.54, r + 0.54, 0.104),
					Quat::from_rotation_y(angle) * Quat::from_rotation_x(FRAC_PI_2),
					86,
					85,
					mat,
				);
			}
			nose(q, l, r - 0.15, -0.54, 0.13, 94, INK);
			nose(q, l, r - 0.51, -0.55, 0.09, 95, TEAL);
		});
	}
	for sign in [-1., 1.] {
		let x = r * sign;
		// Recessed continuous windows between a deep sill and the outer visor.
		for (offset, center, thick, height, mat) in [
			(-0.14, 0.38, 0.58, 1.71, pale),
			(0.1, 1.205, 0.22, 0.11, GILT),
			(-0.24, 3.8, 0.28, 1.76, shade),
			(0.12, 4.35, 0.42, 0.59, pale),
			(0.34, 4.08, 0.34, 0.085, COPPER),
		] {
			q.block(v(x + sign * offset, center, l * 0.5), v(thick, height, l), mat);
		}
		q.group(Detail::Facade, |q| {
			let n = (l / 3.5).ceil() as usize;
			for i in 0..n {
				let z = (i as f32 + 0.42) * l / n as f32;
				q.beam(
					v(x - sign * 0.21, 1.14, z - 0.42),
					v(x - sign * 0.21, 3.32, z + 0.54),
					0.17,
					INK,
				);
				if i % 3 == 0 {
					q.block(v(x + sign * 0.09, 2.29, z), v(0.32, 2.4, 1.44), color);
					q.block(v(x + sign * 0.272, 2.32, z), v(0.065, 2.35, 0.12), GILT);
				}
			}
		});
		// Stressed side plates and a sloped spar under the cantilever.
		if w.level() > 0 {
			let a = v(x * 0.83, -0.91, 0.);
			let end = v(x * 0.83, -0.55, l);
			q.beam(a, end, 0.61, INK);
			q.beam(a - Vec3::Y * 0.38, end - Vec3::Y * 0.34, 0.114, COPPER);
			let start = v(x + sign * 0.51, 0.16, 0.);
			let high = v(x + sign * 0.51, 4.73, 0.58);
			let far = v(x + sign * 0.51, 0.18, l * 0.84);
			q.beam(start, high, 0.64, INK);
			q.beam(high, far, 0.46, TEAL);
			q.beam(start, far, 0.51, INK);
			q.beam(high + Vec3::X * sign * 0.25, far + Vec3::X * sign * 0.25, 0.073, GILT);
		}
		for z in [0., l] {
			if z > 0. && !through {
				continue;
			}
			let gap = if z == 0. { 1.84 } else { 2.08 };
			q.block(
				v(sign * (r + gap) * 0.5, 2.25, z),
				v(r - gap, 4.5, 0.39),
				if through { BONE } else { pale },
			);
			q.block(v(sign * gap, 1.91, z), v(0.19, 3.82, 0.52), TEAL);
			q.block(v(sign * (gap + 0.78), 2.5, z), v(0.174, 2., 0.52), GILT);
		}
	}
	for z in [0., l] {
		if z > 0. && !through {
			continue;
		}
		q.block(v(0., 4.12, z), v(4.41, 1.21, 0.51), INK);
		q.block(v(0., 3.47, z), v(3.22, 0.08, 0.32), LAMP);
	}
	// Stagger half walls to make a second working space in long buildings.
	if l > 13. {
		let sign = if p.roll(940 + u32::from(w.0)) < 0.5 { 1. } else { -1. };
		for (s, t) in [(sign, 0.34), (-sign, 0.68)] {
			q.block(v((r + 1.25) * s * 0.5, 2.26, l * t), v(r - 1.25, 4.52, 0.21), NIGHT);
			q.block(v(1.31 * s, 2.24, l * t), v(0.15, 4.48, 0.31), GILT);
		}
	}
	q.group(Detail::Hall, |q| {
		for s in [-1., 1.] {
			q.block(v(s * 1.06, y + 0.015, l * 0.5), v(0.055, 0.03, l - 0.3), COPPER);
			q.block(v(s * 1.86, 4.51, l * 0.5), v(0.18, 0.22, l - 1.), TEAL);
			q.block(v(s * 1.86, 4.39, l * 0.5), v(0.073, 0.05, l - 1.3), LAMP);
		}
	});
}
