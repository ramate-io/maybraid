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
	let mount = Site::new(SeededHash::new(seed)).mount();
	let p = |x, y, z| mount + v(x, y, z);
	both(&s, vec![p(0., 0.07, 91.), p(0., 0., 12.)], COURT);
	for side in [-1., 1.] {
		let rot = Quat::from_rotation_y(side * 32_f32.to_radians());
		let turn_z = match crown {
			SunCrown::Domes => 87.5,
			SunCrown::Vanes => 90.6,
		};
		let entrance = |r| mount + rot * v(0., 0., r);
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
	path.extend(turn(mount, 0., 4.58, 3));
	path.push(p(0., 0., 11.96));
	both(&s, path, COURT);
	for y in [0., 8., 16.] {
		for i in -2..=2 {
			let yaw = PI + i as f32 * PI / 6.;
			let radial = |r| mount + Quat::from_rotation_y(yaw) * v(0., y, r);
			let mut route: Vec<_> = (0..=36)
				.map(|j| mount + Quat::from_rotation_y(yaw * j as f32 / 36.) * v(0., y, 7.6))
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
				mount + Quat::from_rotation_y(side * PI * j as f32 / 60.) * v(0., 0., 6.63)
			}),
		);
		path.push(p(0., COURT, -12.2));
		both(&s, path, COURT);
	}
	village_walk(seed, crown, &s);
}
// Check the actual finished precinct, including posts, cisterns, trees,
// bridge supports and walls at the ends of the streets.
fn village_walk(seed: u32, crown: SunCrown, s: &Survey) -> usize {
	let hash = SeededHash::new(seed);
	let site = Site::new(hash);
	let plan = streets::Plan::new(site, hash);
	let mut links = plan.streets;
	let gate = site.at(site.axis, 61.);
	let z = if crown == SunCrown::Domes { 57.5 } else { 60.6 };
	let branch = site.at(site.axis, z);
	links.push((gate, branch));
	for side in [-1., 1.] {
		links.push((branch, site.at(site.axis + side * 16.42, z)));
	}
	// Axis-aligned segments can also meet partway down another street.
	let extent =
		|(a, b): (Vec3, Vec3)| (a.min(b) - Vec3::splat(0.001), a.max(b) + Vec3::splat(0.001));
	let touches = |a, b| {
		let (lo, hi) = extent(a);
		let (min, max) = extent(b);
		lo.cmple(max).all() && min.cmple(hi).all()
	};
	let mut connected = vec![(gate, gate)];
	while !links.is_empty() {
		let i = links
			.iter()
			.position(|&l| connected.iter().any(|&r| touches(r, l)))
			.unwrap_or_else(|| panic!("unreachable streets {seed}: {links:?}"));
		let (a, b) = links.swap_remove(i);
		connected.push((a, b));
		let steps = (a.distance(b) / 0.29).ceil() as usize;
		let mut foot = a;
		for j in 0..=steps {
			let at = a.lerp(b, j as f32 / steps as f32).with_y(foot.y);
			foot = s.step(at).unwrap_or_else(|| {
				s.probe(at);
				panic!("street {seed} {at:?}")
			});
		}
	}
	let mut homes = 0;
	for lot in plan.lots {
		let at = |x, z| lot.at + Quat::from_rotation_y(lot.yaw) * v(x, 0., z);
		let x = if lot.garden { -1. } else { 0. };
		let pos = at(x, 0.);
		let front = at(x, 1.) - pos;
		let start = connected
			.iter()
			.filter_map(|&(a, b)| {
				let p = pos.clamp(a.min(b), a.max(b));
				let dist = (p - pos).dot(front);
				(dist > 6. && (pos + dist * front).distance(p) < 0.001).then_some((dist, p))
			})
			.min_by(|a, b| a.0.total_cmp(&b.0))
			.unwrap_or_else(|| panic!("landlocked {seed}: {lot:?}"));
		assert!(start.0 < 12., "{seed}: {lot:?}");
		let start = s.step(start.1).unwrap();
		if lot.garden {
			both(s, vec![start, at(x, 3.)], 0.1);
		} else {
			homes += 1;
			let side = lot.side;
			let mut route = vec![start, at(0., 1.42), at(side * 0.85, 1.)];
			match lot.layout {
				village::Layout::Wing => route.extend([
					at(side * 0.85, -1.76),
					at(side * (lot.half - 1.49), -1.76),
					at(side * (lot.half - 1.49), -0.66),
				]),
				village::Layout::Rear => route.push(at(side * 0.85, -2.2)),
				village::Layout::Screen => route.extend([
					at(side * 0.85, -2.2),
					at(side * 2.51, -2.2),
					at(side * 2.51, 0.77),
					at(side * 0.85, 0.77),
				]),
			}
			both(s, route, 0.12);
		}
	}
	homes
}
#[test]
fn both_crowns_walk() {
	for crown in [SunCrown::Vanes, SunCrown::Domes] {
		tour(73, crown);
	}
}
#[test]
fn both_banks_reach_the_gate() {
	for (seed, crown) in
		[(17, SunCrown::Domes), (3, SunCrown::Vanes), (73, SunCrown::Vanes), (7, SunCrown::Domes)]
	{
		let q = Quarter::two_suns(seed, crown);
		village_walk(seed, crown, &Survey::new(q.parts));
	}
}
#[test]
#[ignore = "Walk 512 complete precincts"]
fn settlement_corpus() {
	let mut range = (usize::MAX, 0);
	let mut total = 0;
	for seed in 0..512 {
		let crown = if seed % 2 == 0 { SunCrown::Domes } else { SunCrown::Vanes };
		let q = Quarter::two_suns(seed, crown);

		let houses = village_walk(seed, crown, &Survey::new(q.parts));
		total += houses;
		range = (range.0.min(houses), range.1.max(houses));
		if [17, 73, 7].contains(&seed) {
			eprintln!("seed {seed}: {houses} homes");
		}
	}
	eprintln!("512 seeds, {total} homes, range {range:?}");
	assert!(range.1 - range.0 >= 5);
}
