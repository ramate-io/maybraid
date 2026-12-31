//! Integration tests for homeostatic mob behavior.
//! Tests the core homeostatic logic without full mob scene spawning.

use bevy::prelude::*;

use crate::homeostatic::{
	HomeostaticCellIndex, HomeostaticMob, HomeostaticMobConfig, HomeostaticRetreat,
	PlayerHomeostaticCell,
};
use crate::plugin::HomeostaticMobsPlugin;

/// Test marker for the player entity
#[derive(Component, Clone, Copy, Debug)]
struct TestPlayer;

/// Test app with just homeostatic systems (no full mob scene spawning)
fn test_app() -> App {
	let mut app = App::new();
	app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::scene::ScenePlugin))
		.add_plugins(bevy::transform::TransformPlugin)
		.add_plugins(HomeostaticMobsPlugin::<TestPlayer>::default());
	// Install the actual shared late-retirement runtime without assembling terrain.
	lod::hcsg::register_session_seed(&mut app, || {});
	app
}

#[test]
fn deterministic_flagging_hits_target_fraction() {
	let target_fraction = 0.33;
	let sample_size = 10_000;

	let mut flagged_count = 0;
	for ix in -50..50 {
		for iz in -50..50 {
			let cell = HomeostaticCellIndex(ix, iz);
			if cell.should_host_mob(target_fraction) {
				flagged_count += 1;
			}
		}
	}

	let actual_fraction = flagged_count as f64 / sample_size as f64;
	let error = (actual_fraction - target_fraction).abs();

	assert!(error < 0.02, "expected ~{target_fraction}, got {actual_fraction} (error {error})");
}

#[test]
fn deterministic_flagging_is_stable() {
	let cell = HomeostaticCellIndex(5, 10);
	let result1 = cell.should_host_mob(0.33);
	let result2 = cell.should_host_mob(0.33);
	assert_eq!(result1, result2, "same cell gives same result");
}

// NOTE: player_cell_resource_tracks_movement removed - needs full mob infrastructure

#[test]
fn mob_enters_retreat_near_boundary() -> anyhow::Result<()> {
	let mut app = test_app();
	let config = app.world().resource::<HomeostaticMobConfig>().clone();

	let home_cell = HomeostaticCellIndex(0, 0);
	let home_center = home_cell.center(config.cell_size);

	// Spawn player in home cell
	let player = app
		.world_mut()
		.spawn((TestPlayer, Transform::from_translation(home_center)))
		.id();

	// Manually spawn a homeostatic mob (simulating what track_player_homeostatic_cell would do)
	let generation = app.world().resource::<PlayerHomeostaticCell>().generation;
	let mob_entity = Entity::PLACEHOLDER;
	let mob = app
		.world_mut()
		.spawn((
			HomeostaticMob { home_cell, generation, mob_entity },
			Transform::from_translation(home_center),
			GlobalTransform::from_translation(home_center),
		))
		.id();

	// Update the mob_entity field to point to itself
	app.world_mut()
		.entity_mut(mob)
		.get_mut::<HomeostaticMob>()
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?
		.mob_entity = mob;

	app.update();

	// Mob should not be in retreat yet
	assert!(app.world().get::<HomeostaticRetreat>(mob).is_none());

	// Move player near the edge of the 3×3 neighborhood
	let retreat_margin = config.retreat_margin;
	let edge_position =
		home_center + Vec3::new(config.cell_size * 1.5 - retreat_margin + 10.0, 0.0, 0.0);

	app.world_mut()
		.entity_mut(player)
		.get_mut::<Transform>()
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?
		.translation = edge_position;

	app.update();

	// Mob should now be in retreat mode
	let retreat = app
		.world()
		.get::<HomeostaticRetreat>(mob)
		.ok_or_else(|| anyhow::anyhow!("mob should be in retreat"))?;

	// Check retreat target is reasonable (toward home, away from player edge)
	let mob_pos = app
		.world()
		.get::<Transform>(mob)
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?
		.translation;
	let to_home = home_center - mob_pos;
	let to_retreat = retreat.target - mob_pos;

	// Retreat target should have positive component toward home (allow for zero if already at home)
	let retreat_len = to_retreat.length();
	let home_len = to_home.length();
	if retreat_len > 0.1 && home_len > 0.1 {
		let retreat_dot_home = to_retreat.normalize().dot(to_home.normalize());
		assert!(
			retreat_dot_home >= -0.1,
			"retreat should not be strongly away from home (dot = {retreat_dot_home})"
		);
	}

	// Check that a POI goal was set for retreat
	let has_poi_goal = app.world().get::<poi_intelligence::PoiGoal>(mob).is_some();
	assert!(has_poi_goal, "retreating mob should have POI goal to drive movement");

	Ok(())
}

#[test]
fn mob_despawns_outside_neighborhood() -> anyhow::Result<()> {
	let mut app = test_app();
	let config = app.world().resource::<HomeostaticMobConfig>().clone();

	let home_cell = HomeostaticCellIndex(0, 0);
	let home_center = home_cell.center(config.cell_size);

	// Spawn player in home cell
	let player = app
		.world_mut()
		.spawn((TestPlayer, Transform::from_translation(home_center)))
		.id();

	// Spawn homeostatic mob
	let generation = app.world().resource::<PlayerHomeostaticCell>().generation;
	let mob_entity = Entity::PLACEHOLDER;
	let mob = app
		.world_mut()
		.spawn((
			HomeostaticMob { home_cell, generation, mob_entity },
			Transform::from_translation(home_center),
		))
		.id();

	app.world_mut()
		.entity_mut(mob)
		.get_mut::<HomeostaticMob>()
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?
		.mob_entity = mob;

	app.update();

	// Mob should exist
	assert!(app.world().get_entity(mob).is_ok());

	// Move player far away (outside 3×3 neighborhood)
	let far_away = home_center + Vec3::new(1000.0, 0.0, 1000.0);
	app.world_mut()
		.entity_mut(player)
		.get_mut::<Transform>()
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?
		.translation = far_away;

	app.update();

	// Mob should be despawned
	assert!(
		app.world().get_entity(mob).is_err(),
		"mob should despawn when player leaves 3×3 neighborhood"
	);

	Ok(())
}

#[test]
fn mob_persists_while_player_in_neighborhood() -> anyhow::Result<()> {
	let mut app = test_app();
	let config = app.world().resource::<HomeostaticMobConfig>().clone();

	let home_cell = HomeostaticCellIndex(0, 0);
	let home_center = home_cell.center(config.cell_size);

	// Spawn player in home cell
	let player = app
		.world_mut()
		.spawn((TestPlayer, Transform::from_translation(home_center)))
		.id();

	// Spawn homeostatic mob
	let generation = app.world().resource::<PlayerHomeostaticCell>().generation;
	let mob_entity = Entity::PLACEHOLDER;
	let mob = app
		.world_mut()
		.spawn((
			HomeostaticMob { home_cell, generation, mob_entity },
			Transform::from_translation(home_center),
		))
		.id();

	app.world_mut()
		.entity_mut(mob)
		.get_mut::<HomeostaticMob>()
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?
		.mob_entity = mob;

	app.update();

	// Move player within 3×3 neighborhood (one cell over)
	let neighbor_cell = HomeostaticCellIndex(1, 0);
	let neighbor_center = neighbor_cell.center(config.cell_size);

	app.world_mut()
		.entity_mut(player)
		.get_mut::<Transform>()
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?
		.translation = neighbor_center;

	app.update();

	// Mob should still exist
	assert!(
		app.world().get_entity(mob).is_ok(),
		"mob should persist when player moves within 3×3 neighborhood"
	);

	Ok(())
}

#[test]
fn retreat_moves_toward_home_and_away_from_player() -> anyhow::Result<()> {
	let mut app = test_app();
	let config = app.world().resource::<HomeostaticMobConfig>().clone();

	let home_cell = HomeostaticCellIndex(0, 0);
	let home_center = home_cell.center(config.cell_size);

	// Spawn player approaching from the right (positive x)
	let player_pos = home_center + Vec3::new(config.cell_size * 1.4, 0.0, 0.0);
	app.world_mut().spawn((TestPlayer, Transform::from_translation(player_pos)));

	// Spawn mob between home center and player
	let generation = app.world().resource::<PlayerHomeostaticCell>().generation;
	let mob_start = home_center + Vec3::new(config.cell_size * 0.3, 0.0, 0.0);
	let mob_entity = Entity::PLACEHOLDER;
	let mob = app
		.world_mut()
		.spawn((
			HomeostaticMob { home_cell, generation, mob_entity },
			Transform::from_translation(mob_start),
			GlobalTransform::from_translation(mob_start),
		))
		.id();

	app.world_mut()
		.entity_mut(mob)
		.get_mut::<HomeostaticMob>()
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?
		.mob_entity = mob;

	// Trigger retreat
	app.update();

	let retreat = app
		.world()
		.get::<HomeostaticRetreat>(mob)
		.ok_or_else(|| anyhow::anyhow!("mob should be in retreat"))?;

	// Retreat target should be left of mob (toward home, away from player)
	assert!(
		retreat.target.x < mob_start.x,
		"retreat target should be left (toward home, away from player): target.x={}, mob.x={}",
		retreat.target.x,
		mob_start.x
	);

	// Check retreat is toward home side
	let home_dir = (home_center - mob_start).normalize_or_zero();
	let retreat_dir = (retreat.target - mob_start).normalize_or_zero();
	let dot = home_dir.dot(retreat_dir);

	assert!(dot > 0.5, "retreat should be strongly toward home (dot = {dot})");

	Ok(())
}

// NOTE: generation_increments_when_changing_cells and generation_does_not_increment_within_same_cell
// removed - need full mob infrastructure for track_player_homeostatic_cell system

#[test]
fn retreat_assignment_owns_the_matching_shared_goal_hold() -> anyhow::Result<()> {
	let mut app = test_app();
	let home_cell = HomeostaticCellIndex(0, 0);
	let generation = app.world().resource::<PlayerHomeostaticCell>().generation;
	app.world_mut().spawn((TestPlayer, Transform::from_xyz(280.0, 0.0, 0.0)));
	let host = app
		.world_mut()
		.spawn((
			HomeostaticMob { home_cell, generation, mob_entity: Entity::PLACEHOLDER },
			Transform::from_xyz(50.0, 0.0, 0.0),
			GlobalTransform::from_translation(Vec3::X * 50.0),
		))
		.id();
	app.update();
	let goal = app
		.world()
		.get::<poi_intelligence::PoiGoal>(host)
		.ok_or_else(|| anyhow::anyhow!("retreat did not assign a shared goal"))?;
	let hold = app
		.world()
		.get::<poi_intelligence::PoiGoalHold>(host)
		.ok_or_else(|| anyhow::anyhow!("retreat did not hold its objective"))?;
	let retreat = app
		.world()
		.get::<HomeostaticRetreat>(host)
		.ok_or_else(|| anyhow::anyhow!("retreat assignment missing"))?;
	assert!(hold.matches(goal));
	assert_eq!(retreat.goal, Some(*hold));
	// Actual pursuit suppression and travel run in shared mob-intelligence tests,
	// with no dependency from generic pursuit back to this population layer.
	Ok(())
}

#[test]
fn retreat_replaces_existing_poi_goal() -> anyhow::Result<()> {
	let mut app = test_app();
	let config = app.world().resource::<HomeostaticMobConfig>().clone();

	let home_cell = HomeostaticCellIndex(0, 0);
	let home_center = home_cell.center(config.cell_size);

	// Spawn player near the edge to trigger retreat
	let edge_position = home_center + Vec3::new(config.cell_size * 1.4, 0.0, 0.0);
	app.world_mut().spawn((TestPlayer, Transform::from_translation(edge_position)));

	// Spawn mob with an existing PoiGoal (simulating a journey)
	let generation = app.world().resource::<PlayerHomeostaticCell>().generation;
	let mob_start = home_center + Vec3::new(config.cell_size * 0.5, 0.0, 0.0);

	let original_goal = poi_intelligence::PoiGoal::new(
		1,
		poi_intelligence::PoiId(999),
		None,
		poi_intelligence::PoiKind::new("test-journey"),
		Vec3::new(500.0, 0.0, 500.0),
		10.0,
		0.0,
		0.0,
	);

	let mob_entity = Entity::PLACEHOLDER;
	let mob = app
		.world_mut()
		.spawn((
			HomeostaticMob { home_cell, generation, mob_entity },
			Transform::from_translation(mob_start),
			GlobalTransform::from_translation(mob_start),
			original_goal,
		))
		.id();

	app.world_mut()
		.entity_mut(mob)
		.get_mut::<HomeostaticMob>()
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?
		.mob_entity = mob;

	app.update();

	// Mob should now have HomeostaticRetreat
	assert!(app.world().get::<HomeostaticRetreat>(mob).is_some(), "mob should be in retreat");

	// The PoiGoal should be replaced with a retreat goal
	let poi_goal = app
		.world()
		.get::<poi_intelligence::PoiGoal>(mob)
		.ok_or_else(|| anyhow::anyhow!("mob should have a POI goal"))?;

	assert_eq!(
		poi_goal.kind,
		poi_intelligence::PoiKind::new("homeostatic-retreat"),
		"POI goal should be replaced with retreat goal"
	);

	Ok(())
}

#[test]
fn retreat_can_be_triggered_and_marked() -> anyhow::Result<()> {
	// Simplified test: verify retreat can be triggered and the marker added.
	// Shared mob tests exercise actual routing/travel; this case checks the assignment.
	let mut app = test_app();
	let config = app.world().resource::<HomeostaticMobConfig>().clone();

	let home_cell = HomeostaticCellIndex(0, 0);
	let home_center = home_cell.center(config.cell_size);

	// Spawn player near edge to trigger retreat
	let edge_position = home_center + Vec3::new(config.cell_size * 1.4, 0.0, 0.0);
	let _player = app
		.world_mut()
		.spawn((TestPlayer, Transform::from_translation(edge_position)))
		.id();

	// Spawn mob between player and home
	let generation = app.world().resource::<PlayerHomeostaticCell>().generation;
	let mob_start = home_center + Vec3::new(config.cell_size * 0.5, 0.0, 0.0);
	let mob_entity = Entity::PLACEHOLDER;
	let mob = app
		.world_mut()
		.spawn((
			HomeostaticMob { home_cell, generation, mob_entity },
			Transform::from_translation(mob_start),
			GlobalTransform::from_translation(mob_start),
		))
		.id();

	app.world_mut()
		.entity_mut(mob)
		.get_mut::<HomeostaticMob>()
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?
		.mob_entity = mob;

	// Before update, no retreat
	assert!(
		app.world().get::<HomeostaticRetreat>(mob).is_none(),
		"mob should not be in retreat initially"
	);

	// Trigger retreat
	app.update();

	// After update, should be in retreat
	assert!(
		app.world().get::<HomeostaticRetreat>(mob).is_some(),
		"mob should enter retreat when player is near edge"
	);

	// Verify retreat target is toward home
	let retreat = app
		.world()
		.get::<HomeostaticRetreat>(mob)
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?;
	assert!(
		retreat.target.xz().distance(home_center.xz()) < 10.0,
		"retreat target should be near home center"
	);

	Ok(())
}

#[test]
fn hysteresis_prevents_boundary_flips() -> anyhow::Result<()> {
	let mut app = test_app();
	let config = app.world().resource::<HomeostaticMobConfig>().clone();

	let home_cell = HomeostaticCellIndex(0, 0);
	let home_center = home_cell.center(config.cell_size);

	// Spawn player just inside the retreat margin (should trigger retreat)
	let retreat_boundary =
		home_center + Vec3::new(config.cell_size * 1.5 - config.retreat_margin + 5.0, 0.0, 0.0);
	let player = app
		.world_mut()
		.spawn((TestPlayer, Transform::from_translation(retreat_boundary)))
		.id();

	// Spawn mob
	let generation = app.world().resource::<PlayerHomeostaticCell>().generation;
	let mob_start = home_center + Vec3::new(config.cell_size * 0.5, 0.0, 0.0);
	let mob_entity = Entity::PLACEHOLDER;
	let mob = app
		.world_mut()
		.spawn((
			HomeostaticMob { home_cell, generation, mob_entity },
			Transform::from_translation(mob_start),
			GlobalTransform::from_translation(mob_start),
		))
		.id();

	app.world_mut()
		.entity_mut(mob)
		.get_mut::<HomeostaticMob>()
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?
		.mob_entity = mob;

	app.update();

	// Should enter retreat
	assert!(app.world().get::<HomeostaticRetreat>(mob).is_some(), "mob should enter retreat");

	// Move player slightly back (but not past hysteresis)
	let slightly_inside =
		home_center + Vec3::new(config.cell_size * 1.5 - config.retreat_margin - 5.0, 0.0, 0.0);
	app.world_mut()
		.entity_mut(player)
		.get_mut::<Transform>()
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?
		.translation = slightly_inside;

	app.update();

	// Should still be in retreat (hysteresis prevents flip)
	assert!(
		app.world().get::<HomeostaticRetreat>(mob).is_some(),
		"mob should stay in retreat due to hysteresis"
	);

	// Move player well inside (past hysteresis margin)
	let well_inside = home_center
		+ Vec3::new(
			config.cell_size * 1.5 - config.retreat_margin - config.retreat_margin - 5.0,
			0.0,
			0.0,
		);
	app.world_mut()
		.entity_mut(player)
		.get_mut::<Transform>()
		.ok_or_else(|| anyhow::anyhow!("missing test component"))?
		.translation = well_inside;

	app.update();

	// Now retreat should be released
	assert!(
		app.world().get::<HomeostaticRetreat>(mob).is_none(),
		"retreat should be released when player moves well inside"
	);

	Ok(())
}

#[test]
fn approaching_a_boundary_wakes_one_neighbor_and_reuses_it_on_backtrack() {
	let mut app = test_app();
	app.world_mut().resource_mut::<HomeostaticMobConfig>().cell_fraction = 1.;
	let player = app.world_mut().spawn((TestPlayer, Transform::IDENTITY)).id();
	let mut homes = app.world_mut().query::<(Entity, &HomeostaticMob)>();
	app.update();
	assert_eq!(homes.iter(app.world()).count(), 1);
	let mut first = None;
	for x in [64., 98., 101., 98., 101., 0.] {
		app.world_mut().entity_mut(player).insert(Transform::from_xyz(x, 0., 0.));
		app.update();
		let mut hosts: Vec<_> = homes
			.iter(app.world())
			.map(|(id, home)| (home.home_cell.0, home.home_cell.1, id))
			.collect();
		hosts.sort_unstable();
		assert_eq!(hosts.len(), 2);
		assert_eq!((hosts[1].0, hosts[1].1), (1, 0));
		assert_eq!(hosts[1].2, *first.get_or_insert(hosts[1].2));
	}
}

#[test]
fn streamed_parties_fill_the_nearby_budget_and_a_quiet_corner_is_bounded() {
	for streamed in [0, 3] {
		let mut app = test_app();
		app.world_mut().resource_mut::<HomeostaticMobConfig>().cell_fraction = 1.;
		let at = Transform::from_xyz(99., 0., 99.);
		app.world_mut().spawn((TestPlayer, at));
		for _ in 0..streamed {
			app.world_mut().spawn((mob_scenes::MobScene::default(), at));
		}
		for _ in 0..4 {
			app.update();
		}
		let count = app.world_mut().query::<&HomeostaticMob>().iter(app.world()).count();
		assert_eq!(count, 3 - streamed);
	}
}
