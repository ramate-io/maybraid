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
	// Width-scaled amplitudes and wavelengths yield ~1.086 here; keep a
	// margin for adaptive chord approximation while requiring real bends.
	assert!(length(&r.path) / v.length() > 1.07);
	assert!(r.bends.iter().all(|b| b.end - b.start > 1000.0 && b.amplitude.abs() > 200.0));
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
		assert!(b.offset(b.start).abs() < 0.001 && b.offset(b.end).abs() < 0.001);
		assert!(b.offset(b.start + 0.01).abs() < 0.001);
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
	assert!(r.bends.iter().all(|b| b.amplitude.abs() > 90.0));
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
