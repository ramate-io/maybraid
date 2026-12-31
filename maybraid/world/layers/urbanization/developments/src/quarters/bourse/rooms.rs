//! Keep every desk and machine beside a clear central aisle. Only the
//! six closest suites need their interior fittings at any given time.
use super::*;

pub(super) fn fit(q: &mut Quarter, p: OverhangPlan, w: Wing) {
	let l = p.length(w);
	let r = p.width(w);
	let job = p.job(w);
	q.group(Detail::Hall, |q| {
		for s in [-1., 1.] {
			let x = s * (1.24 + r * 0.39);
			let z = if l > 13. { l * 0.51 } else { l * (0.5 + s * 0.065) };
			q.section(v(x, 0., z), -s * FRAC_PI_2, |q| match job {
				Use::Foundry => press(q, s),
				Use::Dispatch => {
					if s < 0. {
						press(q, s)
					} else {
						cases(q)
					}
				}
				Use::Nursery => trough(q),
				Use::Archive => shelves(q),
				Use::Dining | Use::Council | Use::Survey => {
					if job == Use::Dining && s < 0. {
						trough(q)
					} else {
						desk(q, job)
					}
				}
			});
			if l > 13. {
				for t in [0.165, 0.845] {
					q.section(v(x, 0., l * t), -s * FRAC_PI_2, |q| {
						if t < 0.5 && s < 0. {
							shelves(q)
						} else if job == Use::Nursery {
							trough(q)
						} else {
							bench(q)
						}
					});
				}
			}
		}
		if !p.crossing(w) {
			q.section(Vec3::Z * (l + 1.42), 0., |q| match job {
				Use::Survey | Use::Archive => desk(q, Use::Survey),
				Use::Nursery => trough(q),
				Use::Dispatch | Use::Foundry => cases(q),
				_ => bench(q),
			});
		}
		if job == Use::Council {
			q.block(v(0., 0.025, l * 0.5), v(1.98, 0.05, l - 0.43), Finish::Brocade.tint(0xb44433));
		}
	});
}

fn desk(q: &mut Quarter, job: Use) {
	furniture::table(q);
	q.group(Detail::Workroom, |q| {
		if job == Use::Dining {
			furniture::benches(q);
			furniture::meal(q);
		} else {
			furniture::scrolls(q);
			if job == Use::Survey {
				// A relief model under a suspended tracing bar.
				for (i, h) in [0.24, 0.56, 0.34, 0.18, 0.46, 0.27].into_iter().enumerate() {
					q.batter(
						v(-0.35 + i as f32 * 0.274, 0.98 + h * 0.5, -0.25),
						v(0.225, h, 0.45),
						0.58,
						TEAL,
					);
				}
				q.beam(v(-1.42, 1.87, -0.54), v(1.42, 1.87, -0.54), 0.07, GILT);
				q.block(v(0., 1.81, -0.54), v(2.34, 0.046, 0.095), SEA);
				for x in [-1.4, 1.4] {
					q.beam(v(x, 0.9, -0.54), v(x, 1.88, -0.54), 0.069, COPPER);
				}
			}
			for x in [-1., 1.] {
				q.block(v(x, 0.28, 1.14), v(0.73, 0.56, 0.65), wood(0x673932));
				q.block(v(x, 0.59, 1.14), v(0.78, 0.09, 0.73), cloth(0xad613e));
			}
		}
	});
}
fn bench(q: &mut Quarter) {
	q.batter(v(0., 0.26, 0.), v(3.16, 0.52, 1.02), 0.93, TEAL);
	q.block(v(0., 0.58, 0.), v(3.22, 0.15, 1.08), cloth(0xd68b49));
	q.block(v(0., 0.9, -0.49), v(3.17, 0.74, 0.18), wood(0x693830));
}
fn cases(q: &mut Quarter) {
	for j in -1..=1 {
		let x = j as f32 * 1.21;
		for k in 0..if j == 0 { 3 } else { 2 } {
			let a = v(x, k as f32 * 0.67 + 0.33, 0.);
			q.block(a, v(1.17, 0.64, 1.32), if k == 0 { TEAL } else { wood(0x975d3e) });
			for dx in [-0.38, 0.38] {
				q.block(a + Vec3::X * dx, v(0.067, 0.68, 1.35), COPPER);
			}
		}
	}
}
fn trough(q: &mut Quarter) {
	q.batter(v(0., 0.41, 0.), v(3.57, 0.82, 1.48), 0.94, TEAL);
	q.block(v(0., 0.82, 0.), v(3.44, 0.08, 1.4), brass(0xc58e52));
	q.block(v(0., 0.865, 0.), v(3.25, 0.052, 1.21), basalt(0x483c37));
	for i in -3..=3 {
		let x = i as f32 * 0.45;
		for s in [-1., 1.] {
			let h = if i % 2 == 0 { 1.47 } else { 0.93 };
			q.blade(
				v(x, 0.85 + h * 0.38, s * 0.21),
				v(0.38, h, 0.19),
				Quat::from_rotation_x(s * 0.54) * Quat::from_rotation_z(x * 0.28),
				matte(if s > 0. { 0x77a685 } else { 0x317d71 }),
			);
		}
	}
}
fn shelves(q: &mut Quarter) {
	for s in [-1., 1.] {
		q.block(v(1.59 * s, 1.48, 0.), v(0.13, 2.96, 1.04), INK);
	}
	for i in 0..5 {
		let y = i as f32 * 0.68 + 0.18;
		q.block(v(0., y, 0.), v(3.34, 0.09, 1.08), wood(0x9a5c38));
		if i == 4 {
			continue;
		}
		q.group(Detail::Fittings, |q| {
			for j in 0..4 {
				let x = j as f32 * 0.75 - 1.12;
				q.block(v(x, y + 0.31, 0.), v(0.689, 0.5, 0.96), [TEAL, NIGHT, RUST][(i + j) % 3]);
				q.block(v(x, y + 0.31, 0.5), v(0.32, 0.12, 0.065), GILT);
			}
		});
	}
}
fn press(q: &mut Quarter, s: f32) {
	// Mineral blanks in a hydraulic jaw. The tilted upper die and the
	// table travel on separate axes.
	q.batter(v(0., 0.54, 0.), v(3.69, 1.08, 1.96), 0.87, INK);
	q.block(v(0., 1.09, 0.), v(3.55, 0.2, 2.), COPPER);
	for x in [-1.4, 1.4] {
		q.beam(v(x, 0.42, -0.12), v(x, 3.48, -0.54), 0.44, TEAL);
		q.cylinder(v(x, 2.24, 0.58), 0.127, 2.29, GILT);
	}
	q.batter(v(0., 3.38, 0.), v(3.86, 0.74, 1.84), 0.74, RUST);
	q.batter(v(0., 2.78, 0.), v(1.9, 0.58, 1.32), 0.66, INK);
	q.block(v(0., 2.48, 0.42), v(1.71, 0.09, 0.46), SEA);
	q.instance(
		Form::Shard,
		v(0., 1.63, 0.),
		v(1.11, 0.84, 1.16),
		Quat::from_rotation_y(s * 0.3),
		glaze(0x58adac),
	);
}
