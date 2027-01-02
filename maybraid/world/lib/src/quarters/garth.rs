//! Physical checks for the temple-garden developments.
#![cfg(test)]
use super::*;
use avian3d::prelude::{Collider, PhysicsPlugins, SpatialQuery, SpatialQueryFilter};
use bevy::ecs::system::RunSystemOnce;
use urbanization_developments::quarters::{
	CloisterSite, GateRole, Precinct, PrecinctUse, SpireRank, SpireSite,
};

fn kinds() -> Vec<(QuarterKind, u32)> {
	vec![
		(QuarterKind::SpireCourt(SpireSite { rank: SpireRank::Principal, ..default() }), 4),
		(QuarterKind::SpireCourt(SpireSite::default()), 5),
		(QuarterKind::HangingCloisters(CloisterSite::default()), 4),
		(QuarterKind::HangingCloisters(CloisterSite::default().fitted(2.)), 5),
		(QuarterKind::Garth(Precinct::new(PrecinctUse::Baths, 2)), 6),
	]
}

fn physics() -> App {
	let mut app = App::new();
	app.add_plugins((
		MinimalPlugins,
		TransformPlugin,
		PhysicsPlugins::default(),
		bevy::asset::AssetPlugin::default(),
		bevy::mesh::MeshPlugin,
	));
	app.finish();
	app.cleanup();
	app
}

/// Walk each route over the real colliders, following the floor.
fn trace(app: &mut App, mut route: Vec<Vec3>) -> anyhow::Result<Option<String>> {
	// Thresholds lie on the edge of their deck. Probe just inside it.
	let n = route.len();
	if n > 1 {
		route[0] = route[0].move_towards(route[1], 0.05);
		route[n - 1] = route[n - 1].move_towards(route[n - 2], 0.05);
	}
	app.world_mut()
		.run_system_once(move |rays: SpatialQuery| {
			let filter = SpatialQueryFilter::default();
			let mut y = route[0].y;
			for w in route.windows(2) {
				let n = (w[0].xz().distance(w[1].xz()) / 0.25).ceil().max(1.) as usize;
				let mut last = w[0].with_y(y);
				for i in 0..=n {
					let p = w[0].lerp(w[1], i as f32 / n as f32).with_y(y);
					let Some(hit) =
						rays.cast_ray(p + Vec3::Y * 0.6, Dir3::NEG_Y, 1.2, true, &filter)
					else {
						return Some(format!("no floor at {p}"));
					};
					y = p.y + 0.6 - hit.distance;
					let now = p.with_y(y);
					let d = now - last;
					if let Ok(dir) = Dir3::new(d.with_y(0.)) {
						let from = last + Vec3::Y * 1.2;
						if rays.cast_ray(from, dir, d.with_y(0.).length(), true, &filter).is_some()
						{
							return Some(format!("wall at {now}"));
						}
					}
					last = now;
				}
				if (y - w[1].y).abs() > 0.4 {
					return Some(format!("ended at {y}, expected {}", w[1]));
				}
			}
			None
		})
		.map_err(|e| anyhow::anyhow!("{e:?}"))
}

#[test]
fn routes_have_continuous_collision_before_and_after_reentry() -> anyhow::Result<()> {
	for (kind, seed) in kinds() {
		let contract = kind.garth_contract(seed).ok_or_else(|| anyhow::anyhow!("contract"))?;
		let mut app = physics();
		for _ in 0..2 {
			let q = Quarter::generate(kind, seed);
			let world = app.world_mut();
			let root = world.spawn(Transform::IDENTITY).id();
			collision(&mut world.commands(), &q, root);
			world.flush();
			app.update();
			app.update();
			for route in &contract.routes {
				if let Some(problem) = trace(&mut app, route.points.clone())? {
					anyhow::bail!("{kind:?} {seed} {}: {problem}", route.name);
				}
			}
			let world = app.world_mut();
			world.despawn(root);
			app.update();
			let world = app.world_mut();
			assert_eq!(world.query::<&Collider>().iter(world).count(), 0);
		}
		assert!(contract.find(GateRole::Public).is_some());
	}
	Ok(())
}

#[test]
fn residents_arrive_and_retire_with_their_development() {
	for (kind, seed) in kinds() {
		let mut app = App::new();
		app.add_plugins((
			MinimalPlugins,
			bevy::asset::AssetPlugin::default(),
			bevy::scene::ScenePlugin,
		));
		let world = app.world_mut();
		for _ in 0..2 {
			let root = world.spawn(Transform::IDENTITY).id();
			let q = Quarter::generate(kind, seed);
			let expected = 3 + q.court_walks.len();
			residents::populate(&mut world.commands(), root, Transform::IDENTITY, kind, seed, q);
			world.flush();
			let mut hosts = world.query_filtered::<(), With<residents::ResidentOf>>();
			assert_eq!(hosts.iter(world).count(), expected, "{kind:?} {seed}");
			world.despawn(root);
			assert_eq!(hosts.iter(world).count(), 0);
		}
	}
}

#[test]
fn landmarks_keep_a_far_silhouette() {
	for (kind, _) in kinds() {
		let reach = kind.skyline_reach().unwrap_or(0.);
		assert!(reach > 79. && kind.skyline_horizon() > 700.);
	}
	let spire = QuarterKind::SpireCourt(SpireSite::default());
	assert!(spire.skyline_horizon() >= 2000.);
	assert!(skyline::mesh(spire.skyline(4).unwrap_or_default()).count_vertices() > 1000);
}
