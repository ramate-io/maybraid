use super::*;
use std::cell::Cell;

fn valley(drop: f32) -> ValleyRoute {
	ValleyRoute::from_profile(
		vec![Vec2::ZERO, Vec2::new(12000.0, 0.0)],
		vec![drop, 0.0],
		vec![drop + 12.0, 12.0],
	)
}
fn bounds() -> Bounds2 {
	Bounds2::from_xz(-5000.0, -5000.0, 20000.0, 5000.0)
}
fn length(path: &[Vec2]) -> f32 {
	path.windows(2).map(|p| p[0].distance(p[1])).sum()
}

#[test]
fn local_floor_permits_successive_asymmetric_bends_below_tall_walls() {
	let v = valley(12.0);
	let calls = Cell::new(0usize);
	let field = |p: Vec2| {
		calls.set(calls.get() + 1);
		12.0 - p.x * 0.001 + (p.y.abs() - 700.0).max(0.0) * 3.0
	};
	let r = ChannelRoute::build(&v, bounds(), 100.0, 300.0, 42, 96, field);
	assert!(r.bends.len() >= 4);
	assert!(length(&r.path) / v.length() > 1.07);
	assert!(r.bends.iter().all(|b| b.end - b.start > 650.0));
	assert!(r.bends.iter().any(|b| b.amplitude.abs() > 300.0));
	assert!(r.bends.windows(2).all(|p| p[0].amplitude * p[1].amplitude < 0.0));
	assert!(r
		.bends
		.windows(2)
		.any(|p| (p[0].amplitude.abs() - p[1].amplitude.abs()).abs() > 10.0));
	assert!(calls.get() <= 12 * 36);
	assert!(r.path.len() <= 96);
	assert_eq!(r.path.first(), v.path.first());
	assert_eq!(r.path.last(), v.path.last());
	assert!(!ChannelRoute::self_crosses(&r.path));
	for b in &r.bends {
		let bank = if b.amplitude > 0.0 { b.available_left } else { b.available_right };
		assert!(b.amplitude.abs() + b.bank_clearance <= bank + 0.001);
		assert!((b.offset(b.start) - b.entry_offset).abs() < 0.001);
		assert!((b.offset(b.end) - b.exit_offset).abs() < 0.001);
	}
}

#[test]
fn only_a_surveyed_rock_face_replaces_the_extra_bank_margin() {
	let field = |p: Vec2| {
		if p.y > 320.0 {
			120.0
		} else if p.y < -320.0 {
			f32::INFINITY
		} else {
			0.0
		}
	};
	let route = ChannelRoute::build(&valley(12.0), bounds(), 100.0, 300.0, 42, 96, field);
	assert!(route.bends.iter().any(|b| b.amplitude > 0.0));
	assert!(route.bends.iter().any(|b| b.amplitude < 0.0));
	for bend in &route.bends {
		let margin = if bend.amplitude > 0.0 { 0.0 } else { 20.0 };
		assert_eq!(bend.bank_clearance, 100.0 + margin);
	}
}

#[test]
fn confinement_is_local_and_steep_grades_do_not_snake() {
	let v = valley(12.0);
	let r = ChannelRoute::build(&v, bounds(), 100.0, 300.0, 42, 96, |p| {
		if p.x < 4500.0 {
			(p.y.abs() - 125.0).max(0.0)
		} else {
			0.0
		}
	});
	assert!(r.bends.iter().all(|b| b.start > 3000.0));
	assert!(r.bends.iter().any(|b| b.start > 6000.0 && b.amplitude.abs() > 200.0));
	let steep = valley(600.0);
	let r = ChannelRoute::build(&steep, bounds(), 100.0, 300.0, 42, 96, |_| 0.0);
	assert!(r.bends.is_empty());
	assert_eq!(r.path, steep.path);
}

#[test]
fn width_controls_bend_scale_and_sampling_is_deterministic_bounded() {
	let v = valley(12.0);
	let narrow = ChannelRoute::build(&v, bounds(), 40.0, 300.0, 42, 96, |_| 0.0);
	let wide = ChannelRoute::build(&v, bounds(), 180.0, 300.0, 42, 96, |_| 0.0);
	assert!(narrow.bends.len() > wide.bends.len());
	assert!(
		wide.bends.iter().map(|b| b.amplitude.abs()).sum::<f32>() / wide.bends.len() as f32
			> narrow.bends.iter().map(|b| b.amplitude.abs()).sum::<f32>()
				/ narrow.bends.len() as f32
	);
	for budget in [2, 3, 9, 33, 96, 192] {
		let a = ChannelRoute::build(&v, bounds(), 80.0, 300.0, 71, budget, |_| 0.0);
		let b = ChannelRoute::build(&v, bounds(), 80.0, 300.0, 71, budget, |_| 0.0);
		assert_eq!(a.path, b.path);
		assert!(a.path.len() <= budget);
		assert!(a.path.iter().all(|&p| bounds().contains(p)));
		assert!(!ChannelRoute::self_crosses(&a.path));
	}
}

#[test]
fn folded_offsets_are_rejected() {
	let v = ValleyRoute::from_profile(
		vec![Vec2::ZERO, Vec2::new(4000.0, 0.0), Vec2::new(4000.0, 150.0), Vec2::new(0.0, 150.0)],
		vec![8.0, 4.0, 3.8, 0.0],
		vec![20.0, 16.0, 15.8, 12.0],
	);
	let r = ChannelRoute::build(&v, bounds(), 100.0, 100.0, 42, 96, |_| 0.0);
	assert!(!ChannelRoute::self_crosses(&r.path));
	assert_eq!(r.path.first(), v.path.first());
	assert_eq!(r.path.last(), v.path.last());
	assert!(ChannelRoute::self_crosses(&[Vec2::ZERO, Vec2::ONE, Vec2::Y, Vec2::X]));
}

#[test]
fn bank_brackets_preserve_available_space_between_coarse_probes() {
	let v = valley(12.0);
	let calls = Cell::new(0usize);
	let r = ChannelRoute::build(&v, bounds(), 100.0, 300.0, 42, 96, |p| {
		calls.set(calls.get() + 1);
		(p.y.abs() - 250.0).max(0.0) * 2.0
	});
	assert!(!r.bends.is_empty());
	// Coarse spacing alone stopped at166m and left <46m for displacement.
	assert!(r.bends.iter().all(|b| b.available_left >= 230.0 && b.available_left <= 260.0));
	assert!(r.bends.iter().any(|b| b.amplitude.abs() > 90.0));
	assert!(calls.get() <= 12 * 36);
}

#[test]
fn lake_mask_keeps_terminal_neck_fixed() {
	let v = valley(12.0);
	let r = ChannelRoute::build(&v, bounds(), 100.0, 300.0, 42, 96, |p| {
		if p.x > 8000.0 {
			f32::INFINITY
		} else {
			0.0
		}
	});
	assert!(r.bends.iter().any(|b| b.end < 8000.0));
	assert!(r.path.iter().filter(|p| p.x >= 8000.0).all(|p| p.y.abs() < 0.001));
	assert_eq!(r.path.last(), v.path.last());
}

#[test]
fn inflections_share_nonzero_slopes_and_drifting_offsets() {
	let v = valley(12.0);
	let r = ChannelRoute::build(&v, bounds(), 100.0, 300.0, 42, 96, |_| 0.0);
	let mut joined = 0;
	for pair in r.bends.windows(2) {
		let (a, b) = (&pair[0], &pair[1]);
		if (a.end - b.start).abs() > 0.01 {
			continue;
		}
		joined += 1;
		assert_eq!(a.exit_offset, b.entry_offset);
		assert_eq!(a.exit_slope, b.entry_slope);
		assert!(a.exit_slope.abs() > 0.01);
		let left = (a.offset(a.end) - a.offset(a.end - 0.1)) / 0.1;
		let right = (b.offset(b.start + 0.1) - b.offset(b.start)) / 0.1;
		assert!((left - right).abs() < 0.01);
	}
	assert!(joined >= 4);
	assert!(r.bends.iter().any(|b| b.entry_offset.abs() > 20.0));
	assert_eq!(r.bends[0].entry_slope, 0.0);
	assert_eq!(r.bends[r.bends.len() - 1].exit_slope, 0.0);
	for b in &r.bends {
		for i in 0..=100 {
			let offset = b.offset(b.start + (b.end - b.start) * i as f32 / 100.0);
			assert!(offset <= b.available_left - b.bank_clearance + 0.001);
			assert!(offset >= -(b.available_right - b.bank_clearance) - 0.001);
		}
	}
}

#[test]
fn spacious_bends_can_loop_but_narrow_banks_and_steep_grades_cannot() {
	let v = valley(12.0);
	let mut loops = 0;
	let mut upstream_sections = 0;
	for seed in [42, 71, 127, 256] {
		let calls = Cell::new(0usize);
		let r = ChannelRoute::build(&v, bounds(), 100.0, 300.0, seed, 96, |_| {
			calls.set(calls.get() + 1);
			0.0
		});
		for bend in r.bends.iter().filter(|b| b.loopback > 0.0) {
			loops += 1;
			// Do not turn upstream where lateral velocity is zero.
			let apex = bend.apex();
			let step = (bend.end - bend.start) * 0.01;
			assert_eq!(bend.along(apex), 0.0);
			assert!(step + bend.along(apex + step) > 0.9 * step);
			assert!(step - bend.along(apex - step) > 0.9 * step);
		}
		upstream_sections += r.path.windows(2).filter(|p| p[1].x < p[0].x).count();
		assert!(!ChannelRoute::self_crosses(&r.path));
		assert!(calls.get() <= 12 * 36);
		let narrow = ChannelRoute::build(&v, bounds(), 100.0, 300.0, seed, 96, |p| {
			(p.y.abs() - 180.0).max(0.0)
		});
		assert!(narrow.bends.iter().all(|b| b.loopback == 0.0));
	}
	assert!(loops > 0 && upstream_sections > 0);
}

#[test]
fn bend_activity_varies_without_exceeding_width_scaled_wave_and_work_limits() {
	let v = valley(12.0);
	let mut quiet_and_active = false;
	for seed in [42, 71, 127, 256] {
		let r = ChannelRoute::build(&v, bounds(), 100.0, 300.0, seed, 96, |_| 0.0);
		let low = r.bends.iter().map(|b| b.amplitude.abs()).fold(f32::INFINITY, f32::min);
		let high = r.bends.iter().map(|b| b.amplitude.abs()).fold(0.0, f32::max);
		quiet_and_active |= high > low * 2.0;
		let mean = r.bends.iter().map(|b| b.end - b.start).sum::<f32>() / r.bends.len() as f32;
		assert!((1000.0..1400.0).contains(&mean));
		assert!(r.path.len() <= 96);
	}
	assert!(quiet_and_active);
}

#[test]
fn resampling_a_steep_lake_inlet_preserves_the_exact_mouth_level() {
	let stations = [0.0, 100.0, 200.0];
	let lake = -417.84262;
	let levels = [-129.31145, lake, lake];
	for station in [100.0, 150.0, 200.0] {
		assert_eq!(ValleyRoute::sample_values(&stations, &levels, station), lake);
	}
}

#[test]
fn secondary_bows_keep_stations_and_respect_rock_lakes_and_budget() {
	let v = valley(12.0);
	let chord =
		ChannelRoute { path: v.path.clone(), distances: v.distances.clone(), bends: Vec::new() };
	let route = |budget, field: fn(Vec2) -> f32| chord.follow_banks(&v, 60.0, 7, budget, field);
	assert!(route(4, |_| 0.0).is_none());
	assert!(route(96, |_| f32::INFINITY).is_none());
	assert!(route(96, |p| p.y.abs()).is_none());
	let open = route(96, |p| p.y.max(0.0)).expect("one open bank");
	assert!(open.path.len() <= 96);
	assert_eq!(open.path.first(), v.path.first());
	assert_eq!(open.path.last(), v.path.last());
	assert!(open.path.iter().all(|p| p.y <= 0.0));
	assert!(open.path.iter().any(|p| p.y < -20.0));
	assert!(open.distances.windows(2).all(|s| s[0] < s[1] && s[1] - s[0] < 500.0));
	assert!(!ChannelRoute::self_crosses(&open.path));
}

#[test]
fn collinear_grade_samples_do_not_hide_a_long_straight() {
	let v = valley(12.0);
	let distances: Vec<_> = (0..=4).map(|i| i as f32 * 200.0).collect();
	let chord = ChannelRoute {
		path: distances.iter().map(|&s| Vec2::X * s).collect(),
		distances,
		bends: Vec::new(),
	};
	let route = chord.follow_banks(&v, 60.0, 7, 5, |_| 0.0).expect("reuse existing stations");
	assert_eq!(route.distances, chord.distances);
	assert_eq!(route.path[0], chord.path[0]);
	assert_eq!(route.path[4], chord.path[4]);
	assert!(route.path[2].y.abs() > 20.0);
}

#[test]
fn local_nodes_resolve_a_confined_trunk_within_its_station_budget() {
	let v = valley(12.0);
	let chord = ChannelRoute {
		path: vec![Vec2::ZERO, Vec2::X * 730.0, Vec2::X * 1240.0],
		distances: vec![0.0, 730.0, 1240.0],
		bends: Vec::new(),
	};
	let confined = |p: Vec2| 20.0 + (p.y.abs() - 50.0).max(0.0) * 2.0;
	assert!(chord.follow_banks(&v, 50.0, 42, 32, confined).is_none());
	assert!(chord.local_channel(&v, 50.0, 42, 5, confined).is_none());
	assert!(chord.local_channel(&v, 50.0, 42, 32, |_| f32::INFINITY).is_none());
	assert!(chord.local_channel(&valley(900.0), 50.0, 42, 32, confined).is_none());
	let local = chord.local_channel(&v, 50.0, 42, 32, confined).expect("room for wet nodes");
	assert!((10..=32).contains(&local.path.len()));
	assert_eq!(local.path.first(), chord.path.first());
	assert_eq!(local.path.last(), chord.path.last());
	assert!(local.distances.windows(2).all(|d| d[1] > d[0]));
	assert!(local.path.iter().all(|p| p.y.abs() <= 50.0));
	assert!(local.path.iter().any(|p| p.y < -10.0));
	assert!(local.path.iter().any(|p| p.y > 10.0));
	assert!(!ChannelRoute::self_crosses(&local.path));
}
