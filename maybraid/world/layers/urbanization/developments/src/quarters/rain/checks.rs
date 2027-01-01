use super::*;
use crate::quarters::walk::{spans, walk};

fn check(seed: u32) -> (usize, usize) {
	let mut q = Quarter::generate(QuarterKind::Raincourt, seed);
	let plan = q.orra.take().unwrap();
	let shell = q.parts.len();
	let mut sizes = Vec::new();
	for id in plan.rooms() {
		let room = plan.detail(id);
		let (at, _) = plan.site(id.house);
		let eye = at + Vec3::Y * (1.65 + if id.upper { RISE } else { 0. });
		let now = plan.select(eye, &[]);
		assert!(now.contains(&id) && now.len() <= OrraPlan::LIMIT);
		assert_eq!(plan.select(eye, &now), now);
		assert_eq!(room.lamps.len(), 1);
		sizes.push(room.parts.len());
		q.parts.extend(room.parts);
	}
	sizes.sort_unstable();
	let resident = shell + sizes.iter().rev().take(OrraPlan::LIMIT).sum::<usize>();
	let bytes =
		resident * size_of::<Instance>() + (q.lamps.len() + OrraPlan::LIMIT) * size_of::<Lamp>();
	if matches!(seed, 0 | 17 | 73 | 114) {
		eprintln!(
			"Orra {seed} {shell} shell {} expanded {resident} resident {bytes} bytes",
			q.parts.len()
		);
	}
	assert_eq!(sizes.len(), 60);
	assert!(bytes <= 256 * 1024, "seed {seed} uses {bytes} bytes");
	let all = spans(&q);
	for id in 0..30 {
		let (at, yaw) = plan.site(id);
		let local: Vec<_> = all
			.iter()
			.copied()
			.filter(|b| {
				b.lo.x < at.x + 10.
					&& b.hi.x > at.x - 10.
					&& b.lo.z < at.z + 4.5
					&& b.hi.z > at.z - 4.5
			})
			.collect();
		let s = if plan.hash(id).unit(13) < 0.5 { -1. } else { 1. };
		let p = |x: f32, z| at + Quat::from_rotation_y(yaw) * v(s * x, 0., z);
		let up = |x, z| p(x, z) + Vec3::Y * RISE;
		walk(&local, &[p(0., -9.), p(0., 7.4)]);
		walk(&local, &[p(0., 4.92), p(-2.85, 4.92), p(-2.85, 4.12)]);
		for j in 0..20 {
			let step =
				p(-2.85, 4. - 0.30 * (j as f32 + 0.5)) + Vec3::Y * (RISE * (j + 1) as f32 / 20.);
			walk(&local, &[step, step]);
		}
		walk(&local, &[up(-2.85, -2.08), up(-2.85, -3.3), up(0., -3.3), up(0., 5.4)]);
		walk(&local, &[up(0., -3.3), up(0., -7.42)]);
	}
	for bank in 0..2 {
		let b = plan.bank(bank);
		let s = b.sign;
		for outer in [false, true] {
			let z = b.z(if outer { 8 } else { 5 });
			let p = b.position(outer, 0) + v(-s * 7.42, RISE, 0.);
			walk(&all, &[p, p.with_z(z)]);
		}
		for i in b.bridges {
			let p = |x: f32, y| v(s * x, RISE + y, b.z(i));
			let lo = b.position(false, i).x.abs();
			let hi = b.position(true, i).x.abs();
			walk(&all, &[p(lo + 5.4, 0.), p(26.52, 0.)]);
			for j in 0..b.steps {
				let step = p(26.62 + (j as f32 + 0.5) * 0.35, 0.16 * (j + 1) as f32);
				walk(&all, &[step, step]);
			}
			walk(
				&all,
				&[p(26.62 + b.steps as f32 * 0.35 + 0.04, b.level()), p(hi - 7.42, b.level())],
			);
		}
		// The shop door probes stop nine metres from the building centre.
		// Connect each one to a continuous lane and its branch crossing.
		let edge = b.position(true, 0).x.abs() - 9.;
		walk(&all, &[v(s * edge, b.level(), b.z(0)), v(s * edge, b.level(), b.z(8))]);
		for lot in 0..6 {
			let z = b.z(lot);
			let x = b.position(false, lot).x.abs() - 9.;
			walk(&all, &[v(0., 0., z), v(s * x, 0., z)]);
		}
		let cut = b.cut();
		walk(&all, &[v(0., 0., cut), v(s * 27.24, 0., cut)]);
		for i in 0..b.steps {
			let p = v(s * (27.35 + (i as f32 + 0.5) * 0.33), (i + 1) as f32 * 0.16, cut);
			walk(&all, &[p, p]);
		}
		walk(&all, &[v(s * 29.15, b.level(), cut), v(s * 46., b.level(), cut)]);
		let at = |x: f32, z| v(s * x, COURT, z);
		walk(
			&all,
			&[
				at(0., 20.4),
				at(0., 24.52),
				at(4., 24.52),
				at(4., 28.32),
				at(4., 29.98),
				at(13.29, 29.98),
				at(13.29, 24.28),
				at(15.25, 24.28),
			],
		);
		for j in 0..60 {
			let foot = at(15.25, 24.8 + (j as f32 + 0.5) * 0.26)
				+ Vec3::Y * ((WALK - COURT) * (j + 1) as f32 / 60.);
			walk(&all, &[foot, foot]);
		}
		walk(
			&all,
			&[v(s * 15.25, WALK, 40.42), v(s * 15.25, WALK, 42.66), v(-44. * s, WALK, 42.66)],
		);
	}
	walk(&all, &[v(0., 0., -44.), v(0., 0., 10.08)]);
	for i in 0..14 {
		let p = v(0., (i + 1) as f32 * 2.35 / 14., 10.18 + (i as f32 + 0.5) * 0.38);
		walk(&all, &[p, p]);
	}
	walk(&all, &[v(0., 2.35, 15.53), v(0., 2.35, 19.8)]);
	(resident, bytes)
}

#[test]
fn orra_routes() {
	assert_eq!(size_of::<OrraPlan>(), 4);
	assert_eq!(size_of::<OrraRoom>(), 2);
	for seed in [73, 0, 17, 114, u32::MAX] {
		check(seed);
	}
}

#[test]
#[ignore = "all Orra streets, upper crossings, service stairs and occupied floors"]
fn orra_corpus() {
	let mut layouts = std::collections::BTreeSet::new();
	let mut peak = (0, 0);
	for seed in 0..512 {
		let plan = OrraPlan(seed);
		let layout = [0, 1].map(|i| {
			let b = plan.bank(i);
			(b.branch, b.steps, b.bridges)
		});
		layouts.insert(layout);
		peak = peak.max(check(seed));
	}
	eprintln!(
		"Orra 512 seeds, {} layouts, {} peak resident instances, {} bytes",
		layouts.len(),
		peak.0,
		peak.1
	);
	assert!(layouts.len() > 300);
}
