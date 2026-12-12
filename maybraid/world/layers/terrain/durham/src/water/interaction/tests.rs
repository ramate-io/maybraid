use crate::water::interaction::*;

fn wet() -> WaterSurfaceSample {
	WaterSurfaceSample {
		surface: 0.0,
		clearance: 4.0,
		rest_normal: Vec3::Y,
		velocity: Vec2::ZERO,
		turbulence: 0.0,
		body_key: 7,
	}
}

fn column() -> WaterColumn {
	WaterColumn { surface: 0.0, bed: -4.0 }
}

fn emission(kind: WaterDisturbanceKind, x: f32) -> ContactEmission {
	ContactEmission {
		origin: Vec3::new(x, 0.0, 0.0),
		velocity: Vec2::X,
		drift: Vec2::ZERO,
		body: 7,
		radius: 0.3,
		strength: 0.2,
		kind,
	}
}

#[test]
fn idle_airborne_and_fully_submerged_do_not_emit() {
	for y in [-3.0, -0.5, 0.02, 2.0] {
		let mut state = WaterContactState::default();
		for i in 0..100 {
			assert!(state
				.advance(Vec3::Y * y, WaterInteractor::default(), i as f32 * 0.016, |_| Ok(Some(
					wet()
				)))
				.is_empty());
		}
	}
}

#[test]
fn fast_landing_detects_crossing_even_when_final_hull_is_submerged() {
	let mut state = WaterContactState::default();
	let actor = WaterInteractor::default();
	state.advance(Vec3::Y * 3.0, actor, 0.0, |_| Ok(Some(wet())));
	let events = state.advance(Vec3::Y * -3.0, actor, 0.1, |_| Ok(Some(wet())));
	assert_eq!(events.len(), 1);
	assert_eq!(events[0].kind, WaterDisturbanceKind::Impact);
	assert_eq!(events[0].origin.y, 0.0);
	assert!(events[0].strength <= 0.65);
}

#[test]
fn horizontal_sweep_finds_water_between_dry_endpoints() {
	let mut state = WaterContactState::default();
	let actor = WaterInteractor::default();
	let sample = |p: Vec2| Ok((p.x > 0.0 && p.x < 2.0).then_some(wet()));
	state.advance(Vec3::new(-1.0, -0.2, 0.0), actor, 0.0, sample);
	let events = state.advance(Vec3::new(3.0, -0.2, 0.0), actor, 0.1, sample);
	assert!(!events.is_empty());
	assert!(events.iter().all(|e| e.origin.x > 0.0 && e.origin.x < 2.0));
	assert!(!state.previous.is_some_and(|p| p.touching));
}

#[test]
fn short_query_gap_preserves_contact_without_false_entry() {
	let mut state = WaterContactState::default();
	let actor = WaterInteractor::default();
	let point = Vec3::Y * -0.2;
	state.advance(point, actor, 0.0, |_| Ok(Some(wet())));
	assert!(state.advance(point, actor, 0.1, |_| Err(())).is_empty());
	assert!(state.advance(point, actor, 0.2, |_| Ok(Some(wet()))).is_empty());
	assert_eq!(state.previous.map(|p| p.time), Some(0.2));
}

#[test]
fn busy_mid_sweep_rolls_back_the_whole_contact() {
	let mut state = WaterContactState::default();
	let actor = WaterInteractor::default();
	state.advance(Vec3::Y * -0.2, actor, 0.0, |_| Ok(Some(wet())));
	assert!(state
		.advance(Vec3::new(2.0, -0.2, 0.0), actor, 0.1, |p| {
			if p.x == 1.0 {
				Err(())
			} else {
				Ok(Some(wet()))
			}
		})
		.is_empty());
	assert_eq!(state.previous.map(|p| p.time), Some(0.0));
	assert_eq!(state.travel, 0.0);
	let events = state.advance(Vec3::new(2.0, -0.2, 0.0), actor, 0.2, |_| Ok(Some(wet())));
	assert_eq!(events.len(), 2);
	assert!(events.iter().all(|e| e.kind == WaterDisturbanceKind::Wake));
}

#[test]
fn extended_query_gap_and_teleport_reset_without_bridge() {
	let actor = WaterInteractor { step_sequence: 99, ..default() };
	for (point, time) in [(Vec3::new(100.0, -0.2, 0.0), 0.1), (Vec3::new(2.0, -0.2, 0.0), 1.0)] {
		let mut state = WaterContactState::default();
		state.advance(Vec3::Y * -0.2, actor, 0.0, |_| Ok(Some(wet())));
		assert!(state.advance(point, actor, time, |_| Ok(Some(wet()))).is_empty());
		assert_eq!(state.travel, 0.0);
	}
}

#[test]
fn grazing_hysteresis_does_not_repeat_entry() {
	let actor = WaterInteractor::default();
	let mut state = WaterContactState::default();
	state.advance(Vec3::ZERO, actor, 0.0, |_| Ok(Some(wet())));
	for (i, y) in [0.03, -0.01, 0.07, 0.01].into_iter().enumerate() {
		assert!(state
			.advance(Vec3::Y * y, actor, (i + 1) as f32 * 0.02, |_| Ok(Some(wet())))
			.is_empty());
	}
}

#[test]
fn distance_spaced_wakes_stop_when_the_swimmer_stops() {
	let actor = WaterInteractor { wake_spacing: 0.75, ..default() };
	let mut state = WaterContactState::default();
	state.advance(Vec3::Y * -0.2, actor, 0.0, |_| Ok(Some(wet())));
	let events = state.advance(Vec3::new(1.6, -0.2, 0.0), actor, 0.1, |_| Ok(Some(wet())));
	assert_eq!(events.len(), 2);
	assert!(events.iter().all(|e| e.kind == WaterDisturbanceKind::Wake));
	assert!((events[0].origin.x - 0.75).abs() < 0.001);
	assert!((events[1].origin.x - 1.5).abs() < 0.001);
	assert!(state
		.advance(Vec3::new(1.6, -0.2, 0.0), actor, 0.2, |_| Ok(Some(wet())))
		.is_empty());
}

#[test]
fn explicit_step_is_consumed_once() {
	let mut state = WaterContactState::default();
	let mut actor = WaterInteractor::default();
	state.advance(Vec3::Y * -0.2, actor, 0.0, |_| Ok(Some(wet())));
	actor.step_sequence += 1;
	let events = state.advance(Vec3::Y * -0.2, actor, 0.1, |_| Ok(Some(wet())));
	assert_eq!(events.len(), 1);
	assert_eq!(events[0].kind, WaterDisturbanceKind::Step);
	assert!(state.advance(Vec3::Y * -0.2, actor, 0.2, |_| Ok(Some(wet()))).is_empty());
}

#[test]
fn dry_barrier_blocks_opposite_shore_even_at_matching_height() {
	let mask =
		WetVisibility::build(Vec3::ZERO, |p| (!(1.0..=1.5).contains(&p.x)).then_some(column()));
	assert!(mask.contains(Vec2::new(0.25, 0.25)));
	assert!(!mask.contains(Vec2::new(2.25, 0.25)));
	assert!(!mask.contains(Vec2::new(2.25, 2.25)));
}

#[test]
fn unknown_dry_and_wrong_height_mask_samples_are_rejected() {
	for sample in [
		None,
		Some(WaterColumn { surface: 2.0, bed: -4.0 }),
		Some(WaterColumn { surface: 0.0, bed: 0.0 }),
	] {
		let mask = WetVisibility::build(Vec3::ZERO, |_| sample);
		assert!(mask.bits.iter().all(|word| *word == 0));
	}
}

#[test]
fn wet_mask_is_world_anchored_and_crosses_a_cell_seam() {
	let sample = |p: Vec2| Some(if p.x < 0.0 { column() } else { column() });
	let mask = WetVisibility::build(Vec3::new(-0.2, 0.0, -0.2), sample);
	assert!(mask.contains(Vec2::new(-1.0, 0.0)));
	assert!(mask.contains(Vec2::new(1.0, 0.0)));
	assert!(!mask.contains(Vec2::splat(100.0)));
}

#[test]
fn history_expires_without_any_successful_queries() {
	let mut history = WaterInteractionHistory::default();
	history.push(
		emission(WaterDisturbanceKind::Step, 0.0),
		0.0,
		WetVisibility::build(Vec3::ZERO, |_| Some(column())),
	);
	history.expire(3.0);
	assert!(history.records().is_empty());
}

#[test]
fn world_epoch_change_removes_all_old_water_events() {
	let mut history = WaterInteractionHistory::default();
	assert!(history.sync_epoch(Some(1)));
	history.push(
		emission(WaterDisturbanceKind::Impact, 0.0),
		0.0,
		WetVisibility::build(Vec3::ZERO, |_| Some(column())),
	);
	assert!(!history.sync_epoch(Some(1)));
	assert_eq!(history.records().len(), 1);
	assert!(history.sync_epoch(Some(2)));
	assert!(history.records().is_empty());
}

#[test]
fn saturation_is_bounded_and_impacts_win_with_stable_ties() {
	let mut history = WaterInteractionHistory::default();
	let mask = WetVisibility::build(Vec3::ZERO, |_| Some(column()));
	for i in 0..100 {
		let mut wake = emission(WaterDisturbanceKind::Wake, 0.0);
		wake.strength = i as f32 * 0.001;
		history.push(wake, 0.0, mask);
	}
	history.push(emission(WaterDisturbanceKind::Impact, 20.0), 0.0, mask);
	assert_eq!(history.records().len(), WATER_HISTORY_LIMIT);
	let first = history.select(0.5, Vec3::ZERO, |_, _| true);
	let again = history.select(0.5, Vec3::ZERO, |_, _| true);
	assert_eq!(first.meta.x, 16.0);
	assert_eq!(first.events[0].shape.z, 1.0);
	assert!((first.events[1].shape.y - 0.037).abs() < 0.00001);
	assert_eq!(first.events.map(|e| e.shape), again.events.map(|e| e.shape));
	assert_eq!(first.events.map(|e| e.origin_birth), again.events.map(|e| e.origin_birth));
	assert_eq!(std::mem::size_of::<WaterDisturbanceUniform>(), 1552);
}

#[test]
fn visibility_culls_by_expanding_extent_and_zero_set_is_empty() {
	let mut history = WaterInteractionHistory::default();
	assert_eq!(history.select(1.0, Vec3::ZERO, |_, _| true).meta.x, 0.0);
	history.push(
		emission(WaterDisturbanceKind::Step, 2.0),
		0.0,
		WetVisibility::build(Vec3::ZERO, |_| Some(column())),
	);
	let visible = |p: Vec3, radius: f32| p.x - radius < 0.0;
	assert_eq!(history.select(0.0, Vec3::ZERO, visible).meta.x, 0.0);
	assert_eq!(history.select(1.5, Vec3::ZERO, visible).meta.x, 1.0);
}

#[test]
fn report_bounded_contact_cpu_cost() {
	let start = std::time::Instant::now();
	let mut query_count = 0;
	let mut history = WaterInteractionHistory::default();
	for i in 0..128 {
		let mask = WetVisibility::build(Vec3::ZERO, |_| {
			query_count += 1;
			Some(column())
		});
		history.push(emission(WaterDisturbanceKind::Wake, i as f32), 0.0, mask);
	}
	let mask_time = start.elapsed();
	let start = std::time::Instant::now();
	for _ in 0..4096 {
		std::hint::black_box(history.select(0.5, Vec3::ZERO, |_, _| true));
	}
	println!("water contact CPU diagnostic: mask {:.2} us/event; {} columns/event; selection {:.2} us/frame; history payload {} bytes; upload {} bytes",
		mask_time.as_secs_f64() * 1e6 / 128.0, query_count / 128,
		start.elapsed().as_secs_f64() * 1e6 / 4096.0,
		std::mem::size_of::<WaterDisturbance>() * WATER_HISTORY_LIMIT,
		std::mem::size_of::<WaterDisturbanceUniform>());
	assert_eq!(query_count / 128, 545);
}
