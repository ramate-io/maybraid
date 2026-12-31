//! Conservative route check on the actual quarter instances. The probe
//! needs a solid horizontal deck underfoot, not just an empty doorway.
use super::*;

#[derive(Clone, Copy)]
struct Bounds {
	lo: Vec3,
	hi: Vec3,
	floor: bool,
}

fn spans(q: &Quarter) -> Vec<Bounds> {
	q.parts
		.iter()
		.filter_map(|p| {
			let radius = match p.form {
				Form::Block | Form::Shard => p.scale * 0.5,
				Form::Arc { .. } => p.scale * vec3(1., 1., 0.5),
				Form::Batter(_) => p.scale * 0.52,
				Form::Frustum(top) => p.scale * vec3(1., 0.5, 1.) * (top as f32 / 1000.).max(1.),
				Form::Ring(tube) => {
					let tube = tube as f32 / 1000.;
					p.scale * vec3(1. + tube, tube, 1. + tube)
				}
				Form::Ellipsoid | Form::Crown => p.scale * 1.15,
				// Runners hang between the deck and the open water.
				Form::Sail(_) => return None,
				_ => panic!("unbounded form {:?}", p.form),
			};
			let half = (p.rotation * Vec3::X).abs() * radius.x
				+ (p.rotation * Vec3::Y).abs() * radius.y
				+ (p.rotation * Vec3::Z).abs() * radius.z;
			Some(Bounds {
				lo: p.center - half,
				hi: p.center + half,
				floor: p.form == Form::Block && (p.rotation * Vec3::Y).y > 0.999,
			})
		})
		.collect()
}

// A 70 cm wide, 1.8 m tall walker. Sample flat runs every 15 cm,
// allowing for hairline plank seams and one riser at the next tread.
fn walk(parts: &[Bounds], path: &[Vec3]) {
	for segment in path.windows(2) {
		let (a, b) = (segment[0], segment[1]);
		let steps = (a.distance(b) / 0.15).ceil().max(1.) as usize;
		let mut supported = vec![false; steps + 1];
		let low = a.min(b) - vec3(0.35, 0.01, 0.35);
		let high = a.max(b) + vec3(0.35, 1.8, 0.35);
		for part in parts {
			if part.lo.cmpgt(high).any() || part.hi.cmplt(low).any() {
				continue;
			}
			for (j, ok) in supported.iter_mut().enumerate() {
				let p = a.lerp(b, j as f32 / steps as f32);
				let d = (part.lo - p).max(p - part.hi);
				let edge = d.x.max(d.z);
				if part.floor && edge <= 0.005 && (part.hi.y - p.y).abs() < 0.005 {
					*ok = true;
				}
				assert!(
					edge >= 0.35 - 1e-4 || part.hi.y <= p.y + 0.19 || part.lo.y >= p.y + 1.8,
					"blocked at {p:?} by {:?}..{:?}",
					part.lo,
					part.hi
				);
			}
		}
		assert!(supported.iter().all(|s| *s), "missing floor from {a:?} to {b:?}");
	}
}

fn check_hall(
	parts: &[Bounds],
	origin: Vec3,
	facing: f32,
	mirror: f32,
	top: u8,
	rise: f32,
	steps: u32,
) {
	let parts: Vec<_> = parts
		.iter()
		.copied()
		.filter(|b| {
			b.lo.x < origin.x + 7.
				&& b.hi.x > origin.x - 7.
				&& b.lo.z < origin.z + 10.
				&& b.hi.z > origin.z - 10.
		})
		.collect();
	for level in 0..=top {
		let p =
			|x: f32, z: f32| origin + vec3(facing * z, level as f32 * rise, -facing * x * mirror);
		walk(&parts, &[p(0., 0.), p(-4.7, 0.), p(-4.7, -2.4)]);
		walk(&parts, &[p(0., 0.), p(0., 4.), p(6., 4.), p(6., 2.4)]);
		walk(&parts, &[p(0., 0.), p(2.37, 0.), p(2.37, -3.56), p(5.4, -3.56)]);
		if level == top {
			continue;
		}
		walk(&parts, &[p(-4.7, -2.4), p(-3.55, -2.4)]);
		let turn = -3.4 + 0.3 * steps as f32;
		let half = |x, z| p(x, z) + Vec3::Y * (rise * 0.5);
		walk(
			&parts,
			&[half(turn + 0.05, -2.4), half(0.65, -2.4), half(0.65, -4.6), half(turn + 0.05, -4.6)],
		);
		for j in 0..steps {
			let d = (j as f32 + 0.5) * 0.3;
			for (x, z, h) in [(-3.4 + d, -2.4, 0.), (turn - d, -4.6, rise * 0.5)] {
				let foot = p(x, z) + Vec3::Y * (h + (j + 1) as f32 * rise / (2 * steps) as f32);
				walk(&parts, &[foot, foot]);
			}
		}
		let up = |x, z| p(x, z) + Vec3::Y * rise;
		walk(&parts, &[up(-3.45, -4.6), up(-4.7, -4.6), up(-4.7, -2.4)]);
	}
}

#[test]
fn loom_workshop_preserves_the_route_at_a_different_rise() {
	use crate::quarters::modern::loom::plan::Plan;
	let mut visited = std::collections::HashSet::new();
	for seed in [73, 114].into_iter().chain(0..128) {
		let plan = Plan::new(&SeededHash::new(seed));
		if !visited.insert((plan.bank as i8, plan.shop, plan.yard.is_some())) {
			continue;
		}
		let mut district = Quarter::generate(QuarterKind::LoomGate, seed);
		// The custom gate and curtain meshes sit above these routes.
		district.parts.retain(|p| !matches!(p.form, Form::Palm(_)));
		let parts = spans(&district);
		let frontage = plan.position(plan.bank, plan.shop);
		let facing = -plan.bank;
		let origin = frontage + Vec3::Y * 0.02;
		walk(&parts, &[vec3(plan.bank * 5.7, 0., frontage.z), frontage + Vec3::X * facing * 6.35]);
		walk(&parts, &[origin + Vec3::X * facing * 6.28, origin]);
		check_hall(&parts, origin, facing, 1., 1, 3.8, 11);
		if let Some(i) = plan.yard {
			let at = plan.position(plan.bank, i);
			walk(&parts, &[at - Vec3::X * 10., at + Vec3::X * 10.]);
		}
	}
	assert_eq!(visited.len(), 12);
}

#[test]
fn routes_between_quays_stairs_workrooms_and_galleries() -> Result<(), &'static str> {
	for seed in [73, 114, 17, 0, 389, u32::MAX] {
		check_routes(seed)?;
	}
	Ok(())
}
#[test]
#[ignore = "full geometric sweep of all 512 plans"]
fn walk_seed_corpus() -> Result<(), &'static str> {
	for seed in 0..512 {
		check_routes(seed)?;
	}
	Ok(())
}
fn check_routes(seed: u32) -> Result<(), &'static str> {
	let mut district = Quarter::generate(QuarterKind::BlackWeir, seed);
	let plan = district.weir.as_deref().ok_or("missing plan")?;
	let mut counts = Vec::new();
	let base = district.parts.len();
	for id in plan.floors() {
		let floor = plan.detail(id);
		counts.push(
			floor.parts.len() * size_of::<Instance>() + floor.lamps.len() * size_of::<Lamp>(),
		);
		district.parts.extend(floor.parts);
	}
	counts.sort_unstable();
	let bytes =
		base * size_of::<Instance>() + counts.iter().rev().take(WeirPlan::LIMIT).sum::<usize>();
	assert!(bytes <= 256 * 1024, "seed {seed} needs {bytes} bytes");
	let parts = spans(&district);
	for z in plan.crossings {
		walk(&parts, &[vec3(-5.3, QUAY, z), vec3(5.3, QUAY, z)]);
	}
	for x in plan.streets {
		let quay = 5.3 * x.signum();
		walk(&parts, &[vec3(quay, QUAY, -25.), vec3(quay, QUAY, 67.)]);
		walk(&parts, &[vec3(x, QUAY, -68.), vec3(x, QUAY, 67.)]);
		for z in plan.alleys {
			walk(&parts, &[vec3(quay, QUAY, z), vec3(x, QUAY, z)]);
		}
	}
	for (i, plot) in plan.plots.iter().enumerate() {
		let start =
			if plot.curb.abs() == 14.5 { 5.3 * plot.x.signum() } else { plan.streets[i % 2] };
		walk(&parts, &[vec3(start, QUAY, plot.z), plot.position(0)]);
		check_hall(
			&parts,
			plot.position(0),
			plot.facing(),
			if plot.mirror { -1. } else { 1. },
			plot.top,
			FLOOR,
			10,
		);
	}
	for &link in &plan.links {
		let [a, b] = plan.ends(link);
		for (id, end) in link.ends.into_iter().zip([a, b]) {
			walk(&parts, &[plan.plot(id).position(id.level), end]);
		}
		if link.route == Route::AlongBank {
			let x = a.x.signum() * 11.9;
			walk(&parts, &[a, vec3(x, a.y, a.z), vec3(x, b.y, b.z), b]);
		} else {
			walk(&parts, &[a, b]);
		}
	}
	Ok(())
}

#[test]
fn seeds_change_adjacencies_without_breaking_landing_constraints() {
	use std::collections::HashSet;
	let mut routes = HashSet::new();
	let mut neighbours = HashSet::new();
	for seed in 0..512 {
		let plan = WeirPlan::generate(seed);
		assert_eq!(plan, WeirPlan::generate(seed));
		assert_eq!(plan.plots.map(|plot| plot.trade).into_iter().collect::<HashSet<_>>().len(), 20);
		assert!(plan.plots[4..6].iter().any(|p| p.trade == rooms::Trade::Pump));
		for (i, p) in plan.plots.iter().enumerate() {
			assert!((p.x - p.curb).abs() > FACE);
			for q in &plan.plots[..i] {
				assert!((p.x - q.x).abs() >= 19. || (p.z - q.z).abs() >= 27.49);
			}
		}
		let mut doors = HashSet::new();
		for &link in &plan.links {
			let [a, b] = plan.ends(link);
			assert_eq!(a.y, b.y);
			if link.route != Route::AlongBank {
				assert_eq!(a.z, b.z);
				assert!(a.distance(b) <= 32.);
			}
			for key in link.ends {
				assert!(doors.insert(key) && key.level > 0 && key.level <= plan.plot(key).top);
			}
		}
		routes.insert(plan.links.iter().map(|l| l.ends.map(|k| k.tower)).collect::<Vec<_>>());
		neighbours.insert((plan.plots[6].trade, plan.plots[7].trade));
	}
	assert_eq!(routes.len(), 16);
	assert_eq!(neighbours.len(), 12);
}

#[test]
fn detail_is_bounded_and_reaches_every_stair() {
	assert_eq!(size_of::<WeirFloor>(), 2);
	let plan = WeirPlan::generate(73);
	let keys: Vec<_> = plan.floors().collect();

	assert_eq!(keys.iter().filter(|f| f.level == 0).count(), 20);
	assert_eq!(keys.iter().collect::<std::collections::HashSet<_>>().len(), keys.len());
	let district = Quarter::generate(QuarterKind::BlackWeir, 73);
	assert!(district.lamps.is_empty());
	assert!(plan.select(Vec3::Y * 93., &keys).is_empty());
	for id in keys.iter().copied() {
		let d = plan.detail(id);
		assert_eq!(d, plan.detail(id));
		assert_eq!(d.lamps.len(), 2);
		assert!(d.views.is_empty());
		assert!(d.parts.iter().all(|p| p.center.is_finite()
			&& p.rotation.is_normalized()
			&& p.scale.min_element() > 0.));
		// Sweep a one-metre grid over each room and its threshold.
		// Offer the selector every possible retention candidate so that
		// competing floors can fill the cap even on a cold test run.
		let yaw = Quat::from_rotation_y(plan.plot(id).facing() * FRAC_PI_2);
		for x in -9..=9 {
			for z in -5..=9 {
				let eye = plan.plot(id).position(id.level) + yaw * vec3(x as f32, 1.75, z as f32);
				let selection = plan.select(eye, &keys);
				assert!(selection.len() <= WeirPlan::LIMIT && selection.contains(&id));
				if id.level > 0 {
					assert!(selection.contains(&WeirFloor { level: id.level - 1, ..id }));
				}
				if id.level < plan.plot(id).top {
					assert!(selection.contains(&WeirFloor { level: id.level + 1, ..id }));
				}
			}
		}
	}
	for &link in &plan.links {
		if link.route == Route::AlongBank {
			continue;
		}
		let [a, b] = plan.ends(link);
		let visible = plan.select(a.midpoint(b) + Vec3::Y * 1.65, &[]);
		assert!(link.ends.iter().all(|id| visible.contains(id)));
	}
	let id = WeirFloor { tower: 19, level: 0 };
	let at = |d| plan.plot(id).position(id.level) + Vec3::X * (FACE + d);
	assert!(!plan.select(at(17.), &[]).contains(&id));
	assert!(plan.select(at(17.), &[id]).contains(&id));
	assert!(!plan.select(at(20.1), &[id]).contains(&id));
	assert!(plan.prefetch(at(24.), &[]).contains(&id));
	assert!(!plan.prefetch(at(25.), &[]).contains(&id));
	assert!(plan.prefetch(at(25.), &[id]).contains(&id));
	assert!(!plan.prefetch(at(28.1), &[id]).contains(&id));
}

#[test]
fn changing_the_facade_keeps_the_same_openings() {
	let plan = WeirPlan::generate(114);
	let mut a = Quarter::default();
	let mut b = Quarter::default();
	plan.place(&mut a, 73);
	plan.place(&mut b, 17);
	assert_ne!(a.parts, b.parts);
	assert_eq!(a.views, b.views);
	let thresholds = |q: &Quarter| {
		q.parts
			.iter()
			.filter(|p| p.finish_kind() == Finish::Glow && p.scale == vec3(0.047, 2.38, 0.07))
			.copied()
			.collect::<Vec<_>>()
	};
	let emitted = thresholds(&a);
	assert_eq!(emitted.len(), 2 * plan.floors().filter(|&key| plan.portal(key)).count());
	assert_eq!(emitted, thresholds(&b));
}
