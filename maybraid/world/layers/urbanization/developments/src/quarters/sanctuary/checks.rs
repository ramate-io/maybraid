use super::super::survey::Survey;
use super::*;

fn follow(s: &Survey, start: Vec3, targets: &[Vec3], end: f32) {
	let mut at = start;
	for &b in targets {
		let delta = (b - at).with_y(0.);
		let n = (delta.length() / 0.055).ceil().max(1.) as usize;
		let step = delta / n as f32;
		for _ in 0..n {
			let next = at + step;
			at = s.step(next).unwrap_or_else(|| {
				s.probe(next);
				panic!("blocked from {at:?} toward {b:?}");
			});
		}
		at.x = b.x;
		at.z = b.z;
	}
	assert!((at.y - end).abs() < 0.049, "ended at {at:?}, expected {end}");
}
fn both(s: &Survey, mut path: Vec<Vec3>, height: f32) {
	follow(s, path[0], &path[1..], height);
	let y = path[0].y;
	path.reverse();
	follow(s, path[0].with_y(height), &path[1..], y);
}
fn turn(center: Vec3, yaw: f32, r: f32, count: u32) -> impl Iterator<Item = Vec3> {
	(0..=count * 120).map(move |j| {
		center + Quat::from_rotation_y(yaw + TAU * (j % 120) as f32 / 120.) * v(0., 0., r)
	})
}
fn tour(seed: u32, crown: SunCrown) {
	let q = Quarter::two_suns(seed, crown);
	let s = Survey::new(q.parts);
	for view in q.views.iter().filter(|v| {
		matches!(
			v.name,
			"sun-room"
				| "sun-garden"
				| "sun-well" | "sun-crown"
				| "sun-bridge"
				| "sun-library"
				| "sun-gate" | "sun-court"
		)
	}) {
		assert!(s.step(view.eye - Vec3::Y * 1.62).is_some(), "{}", view.name);
	}
	let p = |x, y, z| MOUNT + v(x, y, z);
	both(&s, vec![p(0., 0.07, 91.), p(0., 0., 12.)], COURT);
	for side in [-1., 1.] {
		let rot = Quat::from_rotation_y(side * 32_f32.to_radians());
		let turn_z = match crown {
			SunCrown::Domes => 87.5,
			SunCrown::Vanes => 90.6,
		};
		let entrance = |r| MOUNT + rot * v(0., 0., r);
		both(
			&s,
			vec![
				p(0., 0.07, 91.),
				p(0., 0.07, turn_z),
				p(side * 16.42, 0., turn_z),
				p(side * 16.42, 0., 39.),
				entrance(35.),
				entrance(8.),
				p(0., 0., 7.),
			],
			0.,
		);
	}
	let mut path = vec![p(0., 0., 7.)];
	path.extend(turn(MOUNT, 0., 4.58, 3));
	path.push(p(0., 0., 11.96));
	both(&s, path, COURT);
	for y in [0., 8., 16.] {
		for i in -2..=2 {
			let yaw = PI + i as f32 * PI / 6.;
			let radial = |r| MOUNT + Quat::from_rotation_y(yaw) * v(0., y, r);
			let mut route: Vec<_> = (0..=36)
				.map(|j| MOUNT + Quat::from_rotation_y(yaw * j as f32 / 36.) * v(0., y, 7.6))
				.collect();
			route.push(radial(10.76));
			both(&s, route, y);
		}
	}
	for (x, z, n, yaw) in [
		(0., -15., 15, 0.),
		(-10.5, 6., 4, FRAC_PI_2),
		(10.5, 6., 3, -FRAC_PI_2),
		(-10.5, -5., 9, FRAC_PI_2),
		(10.5, -5., 11, -FRAC_PI_2),
	] {
		let center = p(x, COURT, z);
		let mut path = vec![center + Quat::from_rotation_y(yaw) * v(0., 0., 5.14)];
		// Leave the stair at every landing and step into the occupied room.
		let room = center + Quat::from_rotation_y(yaw) * v(0., 0., 0.83);
		path.push(room);
		for _ in 1..n {
			path.extend(turn(center, yaw, 2.8, 1));
			path.push(room);
		}
		both(&s, path, COURT + 3.6 * (n - 1) as f32);
	}
	for (z, y) in [(6., 27.6), (-5., 34.8)] {
		both(&s, vec![p(-7.7, y, z), p(7.7, y, z)], y);
	}
	// The path from the axial stair splits around the mouth of the well.
	for side in [-1., 1.] {
		let mut path = vec![p(0., COURT, 11.96)];
		path.extend(
			(0..=60).map(|j| {
				MOUNT + Quat::from_rotation_y(side * PI * j as f32 / 60.) * v(0., 0., 6.63)
			}),
		);
		path.push(p(0., COURT, -12.2));
		both(&s, path, COURT);
	}
	village_walk(seed, &s);
}
fn village_walk(seed: u32, s: &Survey) {
	for lot in village::lots(SeededHash::new(seed)) {
		let at = |x, z| lot.at + Quat::from_rotation_y(lot.yaw) * v(x, 0., z);
		if lot.garden {
			both(s, vec![at(-1., 6.55), at(-1., 3.)], 0.1);
		} else {
			both(
				s,
				vec![
					at(0., 6.55),
					at(0., 1.42),
					at(lot.side * 0.85, 1.),
					at(lot.side * 0.85, -2.2),
				],
				0.12,
			);
		}
	}
}
#[test]
fn both_crowns_walk() {
	for crown in [SunCrown::Vanes, SunCrown::Domes] {
		tour(73, crown);
	}
}
#[test]
#[ignore = "Walk all 512 settlement plans"]
fn settlement_corpus() {
	let mut range = (usize::MAX, 0);
	for seed in 0..512 {
		let plots = village::lots(SeededHash::new(seed));
		let houses = plots.iter().filter(|p| !p.garden).count();
		assert_eq!(plots.len() - houses, 4);
		range = (range.0.min(houses), range.1.max(houses));
		if [17, 73].contains(&seed) {
			eprintln!("seed {seed}: {houses} homes");
		}
		let mut q = Quarter::default();
		q.block(v(0., -2.5, 0.), v(135., 5., 135.), flagstone(IVORY));
		village::build(&mut q, SeededHash::new(seed));
		village_walk(seed, &Survey::new(q.parts));
	}
	eprintln!("512 seeds, homes {range:?}");
	assert!(range.1 - range.0 >= 5);
}
